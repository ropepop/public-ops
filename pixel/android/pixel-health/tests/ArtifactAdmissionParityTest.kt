package lv.jolkins.pixelorchestrator.runtimeinstaller
import org.junit.Assert.*
import org.junit.Test

class ArtifactAdmissionParityTest {
  @Test fun supportedAccessAdmissionOrderAndFailurePrecedenceMatchFormerOwner() {
    var comparisons=0
    fun compare(old:()->Any?,next:()->Any?) {
      val a=runCatching(old);val b=runCatching(next)
      assertEquals(a.getOrNull(),b.getOrNull())
      assertEquals(a.exceptionOrNull()?.javaClass,b.exceptionOrNull()?.javaClass)
      assertEquals(a.exceptionOrNull()?.message,b.exceptionOrNull()?.message);comparisons++
    }
    fun entry(id:String,url:String="/fixture",required:Boolean=true)=ArtifactEntry(id,url,"","fixture",required=required)
    val lists=listOf(emptyList(),listOf(entry("dropbear-bundle")),listOf(entry("tailscale-bundle")),
      listOf(entry("dropbear-bundle"),entry("tailscale-bundle")),
      listOf(entry("dropbear-bundle"),entry("dropbear-bundle",required=false),entry("tailscale-bundle")))
    val urls=listOf(""," ","\u2007","relative","http://example.invalid/fixture","HTTPS://example.invalid/fixture","/fixture","FILE:///fixture"," file:///fixture ","file://relative")
    for(signature in listOf("none","NONE"," none ","","signed")) for(version in listOf(""," ","\u2007","v1"))
      for(artifacts in lists) for(url in urls) for(required in listOf(false,true)) {
        val configured=artifacts.map {it.copy(url=url,required=required)}
        val manifest=ArtifactManifest(manifestVersion=version,signatureSchema=signature,artifacts=configured)
        compare({LegacyArtifactAdmission.validateManifest(manifest)},{ArtifactAdmission.validateBootstrap(manifest,listOf("dropbear-bundle","tailscale-bundle"),emptyList(),"none")})
        compare({LegacyArtifactAdmission.ensureRequiredArtifactsPresent(manifest,null)},{ArtifactAdmission.validateRequired(manifest,null)})
      }
    for(component in listOf("ssh","vpn")) for(target in listOf("dns","ssh","vpn",""))
      for(schema in listOf(-1,1,2)) for(signature in listOf("none","NONE",""," none ")) for(release in listOf("","\u2007","fixture"))
        for(artifacts in lists.filter { entries -> entries.all { it.id == if(component=="ssh") "dropbear-bundle" else "tailscale-bundle" } }) for(url in urls) {
          val manifest=ComponentReleaseManifest(schema,target,release,signature,artifacts.map {it.copy(url=url)})
          compare({LegacyArtifactAdmission.validateComponentReleaseManifest(component,manifest)},{ArtifactAdmission.validateComponent(component,manifest,true)})
          compare({LegacyArtifactAdmission.ensureComponentReleasePresent(component,manifest)},{ArtifactAdmission.validateComponent(component,manifest,false)})
        }
    for(component in listOf("ssh","vpn")) for(artifacts in lists)
      compare({LegacyArtifactAdmission.orderedComponentReleaseArtifacts(component,artifacts)},{ArtifactAdmission.orderComponent(component,artifacts)})
    println("ARTIFACT_ADMISSION_PARITY_OK comparisons=$comparisons")
  }
}
