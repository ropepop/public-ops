import org.jetbrains.kotlin.gradle.dsl.JvmTarget
import java.time.Instant
import java.time.temporal.ChronoUnit

plugins {
  id("com.android.application")
  id("org.jetbrains.kotlin.android")
  id("org.jetbrains.kotlin.plugin.serialization")
}

fun buildConfigString(value: String): String {
  val escaped = value.replace("\\", "\\\\").replace("\"", "\\\"")
  return "\"$escaped\""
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

android {
  namespace = "lv.jolkins.pixelorchestrator"
  compileSdk = 35

  defaultConfig {
    applicationId = "lv.jolkins.pixelorchestrator"
    minSdk = 29
    targetSdk = 35
    versionCode = 1
    versionName = "0.1.0"
    buildConfigField("String", "ORCHESTRATOR_RELEASE_ID", buildConfigString(orchestratorReleaseId))
    buildConfigField("String", "ORCHESTRATOR_SOURCE_COMMIT", buildConfigString(orchestratorSourceCommit))
    buildConfigField("boolean", "ORCHESTRATOR_SOURCE_DIRTY", orchestratorSourceDirty.toString())
    buildConfigField("String", "ORCHESTRATOR_BUILD_TIME", buildConfigString(orchestratorBuildTime))
  }

  buildTypes {
    release {
      isMinifyEnabled = false
      proguardFiles(
        getDefaultProguardFile("proguard-android-optimize.txt"),
        "proguard-rules.pro"
      )
    }
  }

  compileOptions {
    sourceCompatibility = JavaVersion.VERSION_17
    targetCompatibility = JavaVersion.VERSION_17
  }

  buildFeatures {
    viewBinding = true
    buildConfig = true
  }
}

kotlin {
  compilerOptions {
    jvmTarget.set(JvmTarget.JVM_17)
  }
}

dependencies {
  implementation(project(":core-config"))
  implementation(project(":root-exec"))
  implementation(project(":runtime-installer"))
  implementation(project(":supervisor"))
  implementation(project(":health"))

  implementation("androidx.core:core-ktx:1.13.1")
  implementation("androidx.appcompat:appcompat:1.7.0")
  implementation("androidx.activity:activity-ktx:1.9.3")
  implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.8.6")
  implementation("com.google.android.material:material:1.12.0")

  implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.8.1")
  implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.7.3")

  testImplementation("junit:junit:4.13.2")
  testImplementation("org.jetbrains.kotlinx:kotlinx-coroutines-test:1.8.1")
}
