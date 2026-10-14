package lv.jolkins.pixelorchestrator.coreconfig

import java.io.IOException
import java.nio.ByteBuffer
import java.nio.CharBuffer
import java.nio.charset.StandardCharsets
import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.StandardCopyOption.ATOMIC_MOVE
import java.nio.file.StandardCopyOption.REPLACE_EXISTING
import java.nio.file.attribute.PosixFilePermissions

internal object StackFiles {
  fun readUtf8OrNull(path: Path): String? = try {
    StandardCharsets.UTF_8.newDecoder().decode(ByteBuffer.wrap(Files.readAllBytes(path))).toString()
  } catch (_: IOException) { null }

  fun writeAtomic(path: Path, body: String) {
    var staging: Path? = null
    try {
      val parent = path.parent ?: throw IOException("store path needs a parent")
      val name = path.fileName ?: throw IOException("store path needs a file name")
      Files.createDirectories(parent)
      staging = Files.createTempFile(parent, "$name.", ".tmp", PosixFilePermissions.asFileAttribute(PosixFilePermissions.fromString("rw-------")))
      val encoded = StandardCharsets.UTF_8.newEncoder().encode(CharBuffer.wrap(body))
      val bytes = ByteArray(encoded.remaining())
      encoded.get(bytes)
      Files.write(staging, bytes)
      // Same-directory replacement is atomic; like the former owner, no fsync promise.
      Files.move(staging, path, ATOMIC_MOVE, REPLACE_EXISTING)
    } catch (_: IOException) {
      throw IOException("store write failed")
    } finally {
      staging?.let { try { Files.deleteIfExists(it) } catch (_: IOException) {} }
    }
  }
}
