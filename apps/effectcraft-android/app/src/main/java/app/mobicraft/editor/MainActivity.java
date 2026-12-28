package app.mobicraft.editor;

import android.app.AlertDialog;
import android.app.NativeActivity;
import android.content.ClipData;
import android.content.ContentResolver;
import android.content.ContentValues;
import android.content.DialogInterface;
import android.content.Intent;
import android.database.Cursor;
import android.net.Uri;
import android.os.Build;
import android.os.Environment;
import android.provider.MediaStore;
import android.provider.OpenableColumns;
import android.text.InputType;
import android.util.Log;
import android.view.WindowManager;
import android.webkit.MimeTypeMap;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.Toast;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.List;

/**
 * The app's NativeActivity plus the two system pickers the import screen opens: the gallery
 * (photos and videos) and the file manager (audio).
 *
 * The Rust side calls {@link #pickMedia(String)}. What the user picks is copied into
 * {@code <app files>/imports} (the file manager and the gallery hand out content:// URIs the engine
 * cannot open), and the copied paths are written to {@code imports/picked.txt}, one per line. An
 * empty file means the picker was cancelled. Rust polls that file (storage_access.rs).
 *
 * {@link #editText} works the same way for typing ({@code imports/text.txt}), and
 * {@link #saveToGallery} copies a finished export where the phone's gallery shows it.
 */
public class MainActivity extends NativeActivity {
    private static final String TAG = "Mobicraft";
    private static final int REQ_MEDIA = 4712;
    private static final int REQ_AUDIO = 4713;
    private static final int REQ_ANY = 4714;

    /** Called from native code on any thread. {@code kind}: "media" (gallery) or "audio" (files). */
    public void pickMedia(final String kind) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                launch(kind);
            }
        });
    }

    /** Called from native code: ask for text in a system dialog, with any keyboard and language. */
    public void editText(final String title, final String text) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                try {
                    askText(title, text);
                } catch (Exception e) {
                    Log.e(TAG, "text dialog could not open: " + e);
                    writeText("0");
                }
            }
        });
    }

    private void askText(String title, String text) {
        final EditText field = new EditText(this);
        field.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_MULTI_LINE | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES);
        field.setMaxLines(6);
        field.setText(text);
        field.selectAll();
        FrameLayout room = new FrameLayout(this);
        int pad = Math.round(20 * getResources().getDisplayMetrics().density);
        room.setPadding(pad, pad / 2, pad, 0);
        room.addView(field);
        // Written once, whichever way the dialog closes.
        final String[] answer = {"0"};
        AlertDialog dialog = new AlertDialog.Builder(this, android.R.style.Theme_DeviceDefault_Dialog_Alert)
            .setTitle(title)
            .setView(room)
            .setPositiveButton(android.R.string.ok, new DialogInterface.OnClickListener() {
                @Override
                public void onClick(DialogInterface d, int which) {
                    answer[0] = "1" + field.getText();
                }
            })
            .setNegativeButton(android.R.string.cancel, null)
            .create();
        dialog.setOnDismissListener(new DialogInterface.OnDismissListener() {
            @Override
            public void onDismiss(DialogInterface d) {
                writeText(answer[0]);
            }
        });
        if (dialog.getWindow() != null) {
            dialog.getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_VISIBLE | WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE);
        }
        dialog.show();
        field.requestFocus();
    }

    private void writeText(String answer) {
        write("text", answer);
    }

    /** Called from native code: copy a finished export into the gallery. */
    public void saveToGallery(final String path, String unused) {
        new Thread(new Runnable() {
            @Override
            public void run() {
                String said;
                try {
                    said = "Saved to " + toGallery(new File(path));
                } catch (Exception e) {
                    Log.e(TAG, "gallery: " + e);
                    said = "Could not save to the gallery. The file is in the app's folder.";
                }
                final String message = said;
                runOnUiThread(new Runnable() {
                    @Override
                    public void run() {
                        Toast.makeText(MainActivity.this, message, Toast.LENGTH_LONG).show();
                    }
                });
            }
        }).start();
    }

    private String toGallery(File file) throws Exception {
        if (Build.VERSION.SDK_INT < 29) {
            throw new Exception("needs Android 10");
        }
        String name = file.getName();
        String ext = name.substring(name.lastIndexOf('.') + 1).toLowerCase(java.util.Locale.ROOT);
        String type = MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext);
        if (type == null) {
            type = "video/mp4";
        }
        Uri table;
        String folder;
        if (type.startsWith("audio/")) {
            table = MediaStore.Audio.Media.EXTERNAL_CONTENT_URI;
            folder = Environment.DIRECTORY_MUSIC;
        } else if (type.startsWith("image/")) {
            table = MediaStore.Images.Media.EXTERNAL_CONTENT_URI;
            folder = Environment.DIRECTORY_PICTURES;
        } else {
            table = MediaStore.Video.Media.EXTERNAL_CONTENT_URI;
            folder = Environment.DIRECTORY_MOVIES;
        }
        folder = folder + "/Mobicraft";
        ContentResolver cr = getContentResolver();
        ContentValues v = new ContentValues();
        v.put(MediaStore.MediaColumns.DISPLAY_NAME, name);
        v.put(MediaStore.MediaColumns.MIME_TYPE, type);
        v.put(MediaStore.MediaColumns.RELATIVE_PATH, folder);
        v.put(MediaStore.MediaColumns.IS_PENDING, 1);
        Uri uri = cr.insert(table, v);
        if (uri == null) {
            throw new Exception("no place in the gallery");
        }
        try {
            InputStream in = new FileInputStream(file);
            try {
                OutputStream os = cr.openOutputStream(uri);
                if (os == null) {
                    throw new Exception("could not write");
                }
                try {
                    byte[] buf = new byte[1 << 16];
                    int n;
                    while ((n = in.read(buf)) > 0) {
                        os.write(buf, 0, n);
                    }
                } finally {
                    os.close();
                }
            } finally {
                in.close();
            }
        } catch (Exception e) {
            cr.delete(uri, null, null);
            throw e;
        }
        v.clear();
        v.put(MediaStore.MediaColumns.IS_PENDING, 0);
        cr.update(uri, v, null, null);
        return folder;
    }

    private void launch(String kind) {
        try {
            Intent intent;
            int request;
            if (kind != null && kind.startsWith("any")) {
                // Any file (a project, a LUT, a font ...): the system file manager.
                intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
                intent.addCategory(Intent.CATEGORY_OPENABLE);
                intent.setType("*/*");
                intent.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, "anymany".equals(kind));
                request = REQ_ANY;
            } else if ("audio".equals(kind)) {
                intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
                intent.addCategory(Intent.CATEGORY_OPENABLE);
                intent.setType("audio/*");
                intent.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
                request = REQ_AUDIO;
            } else if (Build.VERSION.SDK_INT >= 33) {
                // The system photo picker: the gallery, photos and videos, several at once.
                intent = new Intent(MediaStore.ACTION_PICK_IMAGES);
                intent.putExtra(MediaStore.EXTRA_PICK_IMAGES_MAX, MediaStore.getPickImagesMaxLimit());
                request = REQ_MEDIA;
            } else {
                intent = new Intent(Intent.ACTION_GET_CONTENT);
                intent.addCategory(Intent.CATEGORY_OPENABLE);
                intent.setType("*/*");
                intent.putExtra(Intent.EXTRA_MIME_TYPES, new String[] {"image/*", "video/*"});
                intent.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
                request = REQ_MEDIA;
            }
            startActivityForResult(intent, request);
        } catch (Exception e) {
            Log.e(TAG, "picker could not open: " + e);
            writeResult(new ArrayList<String>());
        }
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (request != REQ_MEDIA && request != REQ_AUDIO && request != REQ_ANY) {
            return;
        }
        final List<Uri> uris = new ArrayList<Uri>();
        if (result == RESULT_OK && data != null) {
            ClipData clip = data.getClipData();
            if (clip != null) {
                for (int i = 0; i < clip.getItemCount(); i++) {
                    Uri u = clip.getItemAt(i).getUri();
                    if (u != null) {
                        uris.add(u);
                    }
                }
            } else if (data.getData() != null) {
                uris.add(data.getData());
            }
        }
        // Copying a video can take a while: not on the UI thread.
        new Thread(new Runnable() {
            @Override
            public void run() {
                copyAll(uris);
            }
        }).start();
    }

    private void copyAll(List<Uri> uris) {
        List<String> out = new ArrayList<String>();
        File dir = importsDir();
        for (Uri uri : uris) {
            try {
                File f = copy(uri, dir);
                if (f != null) {
                    out.add(f.getAbsolutePath());
                }
            } catch (Exception e) {
                Log.e(TAG, "could not copy " + uri + ": " + e);
            }
        }
        writeResult(out);
    }

    /** The same folder the Rust side reads: getExternalFilesDir(null), else getFilesDir(). */
    private File importsDir() {
        File base = getExternalFilesDir(null);
        if (base == null) {
            base = getFilesDir();
        }
        File dir = new File(base, "imports");
        dir.mkdirs();
        return dir;
    }

    private File copy(Uri uri, File dir) throws Exception {
        ContentResolver cr = getContentResolver();
        String name = displayName(cr, uri);
        if (name == null || name.length() == 0) {
            name = "media";
        }
        // The importer goes by the extension.
        if (name.lastIndexOf('.') < 0) {
            String ext = MimeTypeMap.getSingleton().getExtensionFromMimeType(cr.getType(uri));
            if (ext != null) {
                name = name + "." + ext;
            }
        }
        name = name.replaceAll("[\\\\/:*?\"<>|]", "_");
        // A folder for each file: the layer is named after the file, exactly as in the gallery.
        File own = new File(dir, String.valueOf(System.nanoTime()));
        if (!own.mkdirs()) {
            throw new Exception("could not create " + own);
        }
        File dst = new File(own, name);
        InputStream in = cr.openInputStream(uri);
        if (in == null) {
            return null;
        }
        try {
            OutputStream os = new FileOutputStream(dst);
            try {
                byte[] buf = new byte[1 << 16];
                int n;
                while ((n = in.read(buf)) > 0) {
                    os.write(buf, 0, n);
                }
            } finally {
                os.close();
            }
        } finally {
            in.close();
        }
        return dst;
    }

    private String displayName(ContentResolver cr, Uri uri) {
        Cursor c = null;
        try {
            c = cr.query(uri, new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null);
            if (c != null && c.moveToFirst()) {
                return c.getString(0);
            }
        } catch (Exception e) {
            // No display name: the caller falls back to a generic one.
        } finally {
            if (c != null) {
                c.close();
            }
        }
        return null;
    }

    private void writeResult(List<String> paths) {
        StringBuilder sb = new StringBuilder();
        for (String p : paths) {
            sb.append(p).append('\n');
        }
        write("picked", sb.toString());
    }

    /** Written last, and renamed into place, so Rust never reads half an answer. */
    private void write(String name, String text) {
        try {
            File dir = importsDir();
            File tmp = new File(dir, name + ".tmp");
            FileOutputStream os = new FileOutputStream(tmp);
            try {
                os.write(text.getBytes("UTF-8"));
            } finally {
                os.close();
            }
            if (!tmp.renameTo(new File(dir, name + ".txt"))) {
                Log.e(TAG, "could not publish " + name);
            }
        } catch (Exception e) {
            Log.e(TAG, "could not write " + name + ": " + e);
        }
    }
}
