import org.jetbrains.kotlin.gradle.dsl.JvmTarget
import org.gradle.api.tasks.Exec
import org.gradle.api.tasks.WriteProperties
import org.gradle.api.tasks.testing.Test
import java.time.Instant
import java.time.temporal.ChronoUnit
import java.security.KeyStore
import java.security.MessageDigest
import java.util.Properties
import java.util.zip.ZipFile

plugins {
  id("com.android.application")
  id("org.jetbrains.kotlin.android")
  id("org.jetbrains.kotlin.plugin.compose")
  id("org.jetbrains.kotlin.plugin.serialization")
}

val fallbackBuildTime = Instant.now().truncatedTo(ChronoUnit.SECONDS).toString()
val fallbackReleaseId = "local-${fallbackBuildTime.replace(Regex("[-:]"), "").removeSuffix("Z")}Z"
val orchestratorReleaseId = providers.environmentVariable("ORCHESTRATOR_RELEASE_ID")
  .orElse(fallbackReleaseId)
  .get()
val orchestratorSourceCommit = providers.environmentVariable("ORCHESTRATOR_SOURCE_COMMIT")
  .orElse("uncommitted")
  .get()
val orchestratorSourceDirty = providers.environmentVariable("ORCHESTRATOR_SOURCE_DIRTY")
  .orElse("true")
  .get()
  .toBooleanStrictOrNull()
  ?: error("ORCHESTRATOR_SOURCE_DIRTY must be true or false")
val orchestratorBuildTime = providers.environmentVariable("ORCHESTRATOR_BUILD_TIME")
  .orElse(fallbackBuildTime)
  .get()

val runtimeKeystore = providers.environmentVariable("OPS_ANDROID_KEYSTORE_FILE").orNull
val expectedSigner = "a52b49620dbfe650b8bd23dfed9d402874670058c21169f24cd9a700945dcee9"

android {
  namespace = "lv.jolkins.pixelorchestrator"
  compileSdk = 35

  defaultConfig {
    applicationId = "lv.jolkins.pixelorchestrator"
    minSdk = 29
    targetSdk = 35
    versionCode = 1
    versionName = "0.1.0"
    ndk { abiFilters += "arm64-v8a" }
    testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
  }

  buildTypes {
    debug { isDebuggable = false }
    release {
      isMinifyEnabled = false
      proguardFiles(
        getDefaultProguardFile("proguard-android-optimize.txt"),
        "proguard-rules.pro"
      )
    }
  }

  if (runtimeKeystore != null) {
    fun signingInput(name: String) = providers.environmentVariable(name).orNull
      ?.takeIf { it.isNotEmpty() } ?: error("$name is required for runtime signing")
    val runtimePassword = signingInput("OPS_ANDROID_KEYSTORE_PASSWORD")
    val runtimeAlias = signingInput("OPS_ANDROID_KEY_ALIAS")
    val runtimeKeyPassword = signingInput("OPS_ANDROID_KEY_PASSWORD")
    val runtimeFile = file(runtimeKeystore)
    val store = KeyStore.getInstance(runtimeFile, runtimePassword.toCharArray())
    val certificate = store.getCertificate(runtimeAlias)
      ?: error("The supplied Android signing alias has no certificate")
    val fingerprint = MessageDigest.getInstance("SHA-256")
      .digest(certificate.encoded).joinToString("") { "%02x".format(it) }
    check(fingerprint == expectedSigner) { "Android signing certificate does not match the existing release" }
    signingConfigs.getByName("debug") {
      storeFile = runtimeFile
      storePassword = runtimePassword
      keyAlias = runtimeAlias
      keyPassword = runtimeKeyPassword
    }
    buildTypes.getByName("release").signingConfig = signingConfigs.getByName("debug")
  }

  compileOptions {
    sourceCompatibility = JavaVersion.VERSION_17
    targetCompatibility = JavaVersion.VERSION_17
  }

  buildFeatures {
    compose = true
    buildConfig = true
  }

  packaging { dex.useLegacyPackaging = true }
}

// Release identity belongs to APK packaging, outside the JVM test classpath.
val orchestratorProvenanceDir = layout.buildDirectory.dir("generated/orchestratorProvenance")
val writeOrchestratorProvenance by tasks.registering(WriteProperties::class) {
  destinationFile.set(orchestratorProvenanceDir.map { it.file("orchestrator-release.properties") })
  property("releaseId", orchestratorReleaseId)
  property("sourceCommit", orchestratorSourceCommit)
  property("sourceDirty", orchestratorSourceDirty)
  property("builtAt", orchestratorBuildTime)
}
android.sourceSets.getByName("main").assets.srcDir(orchestratorProvenanceDir)
tasks.matching { it.name == "assembleDebug" }.configureEach {
  doLast {
    ZipFile(layout.buildDirectory.file("outputs/apk/debug/app-debug.apk").get().asFile).use { apk ->
      check(apk.getEntry("orchestrator-release.properties") == null) { "Obsolete Java release resource is packaged" }
      val entry = checkNotNull(apk.getEntry("assets/orchestrator-release.properties")) {
        "Packaged release provenance is missing"
      }
      val properties = Properties().apply { apk.getInputStream(entry).use { load(it) } }
      val expected = mapOf(
        "releaseId" to orchestratorReleaseId,
        "sourceCommit" to orchestratorSourceCommit,
        "sourceDirty" to orchestratorSourceDirty.toString(),
        "builtAt" to orchestratorBuildTime
      )
      check(properties.stringPropertyNames() == expected.keys) { "Packaged release provenance fields differ" }
      for ((name, value) in expected) {
        check(properties.getProperty(name) == value) { "Packaged release provenance differs for $name" }
      }
    }
    println("APK release provenance matches the current build")
  }
}

val ticketRootKeyboardAssetDir = layout.buildDirectory.dir("generated/ticketRootKeyboardAssets")
val ticketRootKeyboardAsset = ticketRootKeyboardAssetDir.map { it.file("ticket-root-keyboard") }
val buildTicketRootKeyboard by tasks.registering(Exec::class) {
  val goProject = layout.projectDirectory.dir("../../tools/go")
  val buildScript = layout.projectDirectory.file("../../tools/build_ticket_root_keyboard.sh")
  inputs.files(fileTree(goProject) { include("cmd/ticket-root-keyboard/**/*.go", "go.mod", "go.sum") })
  inputs.file(buildScript)
  outputs.file(ticketRootKeyboardAsset)
  doFirst {
    ticketRootKeyboardAsset.get().asFile.parentFile.mkdirs()
  }
  commandLine(buildScript.asFile.absolutePath, ticketRootKeyboardAsset.get().asFile.absolutePath)
}

val checkComponentRegistry by tasks.registering(Exec::class) {
  val registry = layout.projectDirectory.file("../../runtime/modules.yaml")
  val generatedAsset = layout.projectDirectory.file("src/main/assets/runtime/component-registry.json")
  val generator = layout.projectDirectory.file("../../tools/sync_component_registry.py")
  inputs.files(registry, generatedAsset, generator)
  commandLine("python3", generator.asFile.absolutePath, "--check")
}

val pixelRuntimeCleanupAssetDir = layout.buildDirectory.dir("generated/pixelRuntimeCleanupAsset")
val pixelRuntimeCleanupAsset = pixelRuntimeCleanupAssetDir.map {it.file("pixel-runtime-cleanup")}
val buildPixelRuntimeCleanup by tasks.registering(Exec::class) {
  val goProject = layout.projectDirectory.dir("../../tools/go")
  val buildScript = layout.projectDirectory.file("../../tools/build_runtime_cleanup.sh")
  inputs.files(fileTree(goProject) {
    include("cmd/pixel-runtime-cleanup/**/*.go", "internal/jsonvalue/**/*.go", "go.mod")
    exclude("**/*_test.go")
  })
  inputs.file(buildScript)
  outputs.file(pixelRuntimeCleanupAsset)
  commandLine(buildScript.asFile.absolutePath, pixelRuntimeCleanupAsset.get().asFile.absolutePath)
}

val buildPixelRuntimeCleanupHost by tasks.registering(Exec::class) {
  val goProject = layout.projectDirectory.dir("../../tools/go")
  inputs.files(fileTree(goProject) {
    include("cmd/pixel-runtime-cleanup/**/*.go", "internal/jsonvalue/**/*.go", "go.mod", "Makefile")
    exclude("**/*_test.go")
  })
  outputs.file(goProject.file("bin/pixel-runtime-cleanup"))
  commandLine("make", "-C", goProject.asFile.absolutePath, "bin/pixel-runtime-cleanup")
}
tasks.withType<Test>().configureEach { dependsOn(buildPixelRuntimeCleanupHost) }

android.sourceSets.getByName("main").assets.srcDir(ticketRootKeyboardAssetDir)
android.sourceSets.getByName("main").assets.srcDir(pixelRuntimeCleanupAssetDir)
tasks.matching { task ->
  task.name.startsWith("merge") && task.name.endsWith("Assets") || task.name.contains("Lint", ignoreCase = true)
}.configureEach {
  dependsOn(writeOrchestratorProvenance, buildTicketRootKeyboard, checkComponentRegistry, buildPixelRuntimeCleanup)
}

kotlin {
  compilerOptions {
    jvmTarget.set(JvmTarget.JVM_17)
  }
}

dependencies {
  implementation(project(":runtime-core"))

  implementation("androidx.core:core-ktx:1.13.1")
  implementation("androidx.appcompat:appcompat:1.7.0")
  implementation("androidx.activity:activity-ktx:1.9.3")
  implementation("androidx.activity:activity-compose:1.9.3")
  implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.8.6")
  implementation("androidx.lifecycle:lifecycle-runtime-compose:2.8.6")
  implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.8.6")
  implementation("com.google.android.material:material:1.12.0")

  val composeBom = platform("androidx.compose:compose-bom:2025.04.01")
  implementation(composeBom)
  androidTestImplementation(composeBom)
  implementation("androidx.compose.foundation:foundation")
  implementation("androidx.compose.material:material-icons-core")
  implementation("androidx.compose.material3:material3")
  implementation("androidx.compose.ui:ui")
  implementation("androidx.compose.ui:ui-tooling-preview")
  debugImplementation("androidx.compose.ui:ui-test-manifest")

  implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.8.1")
  implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.7.3")
  implementation("com.squareup.okhttp3:okhttp:4.12.0")

  testImplementation("junit:junit:4.13.2")
  testImplementation("org.jetbrains.kotlinx:kotlinx-coroutines-test:1.8.1")
  testImplementation("com.squareup.okhttp3:mockwebserver:4.12.0")
  androidTestImplementation("androidx.compose.ui:ui-test-junit4")
  androidTestImplementation("androidx.test.ext:junit:1.2.1")
  androidTestImplementation("androidx.test:runner:1.6.2")
}
