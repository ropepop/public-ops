package lv.jolkins.pixelorchestrator.app.ticket

import kotlinx.coroutines.runBlocking
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import okhttp3.mockwebserver.SocketPolicy
import org.junit.Assert.*
import org.junit.Test

class TicketSpacetimeHttpTest {
  private fun MockWebServer.origin() = url("/").newBuilder().host("127.0.0.1").build().toString().removeSuffix("/")

  @Test fun healthyRequestsReuseTheirConnectionWithoutReplayingAmbiguousWrites() = runBlocking {
    MockWebServer().use { server ->
      server.enqueue(MockResponse().setBody("one"))
      server.enqueue(MockResponse().setBody("two"))
      server.enqueue(MockResponse().setSocketPolicy(SocketPolicy.DISCONNECT_AFTER_REQUEST))
      server.start()
      val client = TicketSpacetimeHttpClient(server.origin(), "test-token", 1_000)
      assertEquals("one", client.post("/call", "application/json", "[]"))
      assertEquals("two", client.post("/call", "application/json", "[]"))
      assertEquals(0, server.takeRequest().sequenceNumber)
      assertEquals(1, server.takeRequest().sequenceNumber)
      assertTrue(runCatching { client.post("/call", "application/json", "[]") }.isFailure)
      assertEquals(3, server.requestCount)
    }
  }

  @Test fun commandAndLogRequestsKeepSeparateCredentials() = runBlocking {
    MockWebServer().use { server ->
      server.start()
      for ((path, token, type) in listOf(Triple("/sql", "command", "text/plain; charset=utf-8"), Triple("/log", "log", "application/json"))) {
        server.enqueue(MockResponse().setBody("recorded"))
        val content = if (path == "/log") "{}" else "biļete"
        val response = TicketSpacetimeHttpClient(server.origin(), token, 1_000)
          .post(path, type, content, readResponse = path == "/sql")
        val request = server.takeRequest()
        assertEquals(if (path == "/sql") "recorded" else "", response)
        assertEquals("POST", request.method)
        assertEquals(path, request.path)
        assertEquals("Bearer $token", request.getHeader("Authorization"))
        assertEquals(type, request.getHeader("Content-Type"))
        assertEquals(content, request.body.readUtf8())
      }
    }
  }

  @Test fun redirectsAndErrorsCannotExposePrivateDataOrChangeTarget() = runBlocking {
    MockWebServer().use { server ->
      server.enqueue(MockResponse().setResponseCode(307).addHeader("Location", "/unexpected"))
      server.enqueue(MockResponse().setResponseCode(400).setBody("unknown reducer; private-response-value"))
      server.start()
      val client = TicketSpacetimeHttpClient(server.origin(), "command", 1_000)
      for ((path, status) in listOf("/redirect" to 307, "/missing" to 400)) {
        val error = runCatching { client.post(path, "application/json", "[]") }.exceptionOrNull() as TicketSpacetimeCallException
        assertEquals(status, error.httpCode)
        assertEquals(status == 400, error.reducerUnavailable)
        assertFalse(error.toString().contains("private-response-value"))
        assertEquals(path, server.takeRequest().path)
      }
      assertEquals(2, server.requestCount)
    }
  }
}
