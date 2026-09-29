package lv.jolkins.pixelorchestrator.app.ticket;

import java.io.InputStream;
import java.security.MessageDigest;
import java.util.zip.ZipFile;

/** Test APK only: checks loading from the installed product APK in app_process. */
public final class TicketRootNativeLoadMain {
  public static void main(String[] args) throws Exception {
    if (args.length != 1) throw new IllegalArgumentException("expected installed APK");
    String entry = "lib/arm64-v8a/libpixel_health.so";
    MessageDigest digest = MessageDigest.getInstance("SHA-256");
    try (ZipFile apk = new ZipFile(args[0]); InputStream input = apk.getInputStream(apk.getEntry(entry))) {
      byte[] block = new byte[8192];
      int count;
      while ((count = input.read(block)) >= 0) digest.update(block, 0, count);
    }
    System.load(args[0] + "!/" + entry);
    StringBuilder hash = new StringBuilder();
    for (byte value : digest.digest()) hash.append(String.format("%02x", value & 255));
    System.out.println("NATIVE_APK_LOAD_OK sha256=" + hash);
  }
}
