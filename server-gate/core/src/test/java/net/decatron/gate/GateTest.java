package net.decatron.gate;

import static org.junit.jupiter.api.Assertions.*;

import com.sun.net.httpserver.HttpServer;
import java.io.IOException;
import java.net.InetSocketAddress;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import org.junit.jupiter.api.*;
import org.junit.jupiter.api.io.TempDir;

class GateTest {
    static final Brand BRAND = new Brand("Launcher X", "Marca", "https://ejemplo.net", "9.9");
    static final UUID ANA = UUID.fromString("11111111-1111-4111-8111-111111111111"), BETO = UUID.fromString("22222222-2222-4222-8222-222222222222");
    static final String KEY = "dsg_secreta";

    @TempDir Path dir;
    HttpServer web;
    volatile int status = 200;
    volatile String reply;
    final List<String> asked = new ArrayList<>(), log = new ArrayList<>();
    int rechecks;

    final Gate.Host host = new Gate.Host() {
        public String minecraft() { return "1.21.1"; }
        public String loader() { return "fabric"; }
        public String folder() { return "config"; }
        public int online() { return 3; }
        public void recheck() { rechecks++; }
        public void info(String t) { log.add(t); }
        public void warn(String t) { log.add(t); }
    };

    static String list(boolean active, String code, UUID... ids) {
        return "{\"success\":true,\"series\":\"Islas\",\"active\":" + active + ",\"code\":" + (code == null ? "null" : "\"" + code + "\"") + ",\"pollSeconds\":20,\"players\":["
                + String.join(",", java.util.Arrays.stream(ids).map(u -> "\"" + u.toString().replace("-", "") + "\"").toList()) + "]}";
    }

    @BeforeEach void up() throws IOException {
        web = HttpServer.create(new InetSocketAddress("127.0.0.1", 0), 0);
        web.createContext("/api/series-gate/sync", x -> {
            asked.add(x.getRequestHeaders().getFirst("Authorization") + " " + new String(x.getRequestBody().readAllBytes(), StandardCharsets.UTF_8));
            byte[] b = reply.getBytes(StandardCharsets.UTF_8);
            x.sendResponseHeaders(status, b.length);
            x.getResponseBody().write(b);
            x.close();
        });
        web.start();
    }
    @AfterEach void down() { web.stop(0); }

    Gate gate(String key, String lang) throws IOException {
        Files.writeString(dir.resolve(GateConfig.FILE), "key=" + key + "\nlanguage=" + lang + "\nurl=http://127.0.0.1:" + web.getAddress().getPort() + "/\n");
        return new Gate(dir, host, BRAND);
    }

    @Test void soloEntranLosAceptadosYLosAdministradores() throws IOException {
        Gate g = gate(KEY, "es");
        assertTrue(g.open());
        assertTrue(g.check(ANA, "Ana_1", false, false).contains("arrancando"));
        assertNull(g.check(BETO, "Ana_1", true, false));
        reply = list(true, "abc123", ANA);
        g.sync();
        assertNull(g.check(ANA, "Ana_1", false, false));
        assertEquals("No estás en la serie «Islas».\nSolicita entrar desde Launcher X con el código abc123.", g.check(BETO, "Ana_1", false, false));
        assertEquals("Bearer dsg_secreta {\"mod\":\"9.9\",\"minecraft\":\"1.21.1\",\"loader\":\"fabric\",\"online\":3}", asked.get(0));
        assertEquals(1, rechecks);
        reply = list(true, null);
        g.sync();
        assertTrue(g.check(ANA, "Ana_1", false, false).contains("Pídele el código al streamer"));
        assertEquals(2, rechecks);
    }

    static String passes(String list, UUID... ids) {
        return list.substring(0, list.length() - 1) + ",\"passes\":[" + String.join(",", java.util.Arrays.stream(ids).map(u -> "\"" + u + "\"").toList()) + "]}";
    }

    @Test void seEntraSoloConElPaseDelLauncher() throws IOException {
        Gate g = gate(KEY, "es");
        g.open();
        reply = passes(list(true, null, ANA, BETO), ANA);
        g.sync();
        assertNull(g.enter(ANA, "Ana_1", false));
        assertEquals("Esta serie se juega desde Launcher X.\nÁbrelo, entra a «Islas» y pulsa «Jugar».\n\n¿Ya lo hiciste? Prueba otra vez en unos segundos.", g.enter(BETO, "Ana_1", false));
        assertNull(g.enter(BETO, "Ana_1", true));
        // Se vence el pase: ya no entra, pero si está dentro no se le saca. Los pases no llenan el registro
        int lines = log.size();
        reply = passes(list(true, null, ANA, BETO));
        g.sync();
        assertNotNull(g.enter(ANA, "Ana_1", false));
        assertNull(g.check(ANA, "Ana_1", false, false));
        assertEquals(lines, log.size());
        // Tener pase no sirve si no está aceptado
        reply = passes(list(true, null, BETO), ANA, BETO);
        g.sync();
        assertTrue(g.enter(ANA, "Ana_1", false).contains("No estás en la serie"));
        // Decatron se cae y el servidor se reinicia: quien tenía pase vuelve a entrar; los demás, no
        web.stop(0);
        Gate again = gate(KEY, "es");
        again.open();
        again.sync();
        assertNull(again.enter(BETO, "Ana_1", false));
        assertNotNull(again.enter(ANA, "Ana_1", false));
    }

    @Test void losTextosDelStreamerReemplazanALosDeFabrica() throws IOException {
        Gate g = gate(KEY, "es");
        g.open();
        String own = ",\"messages\":{\"noPass\":\"\u00a7aHola {player}\\nusa {launcher}\",\"removed\":\"Chau\",\"inactive\":\"Cerrado\",\"raro\":[1]}}";
        reply = passes(list(true, null, ANA)).replaceAll("}$", java.util.regex.Matcher.quoteReplacement(own));
        g.sync();
        assertEquals("\u00a7aHola Ana_1\nusa Launcher X", g.enter(ANA, "Ana_1", false));
        assertEquals("Chau", g.check(BETO, "Beto", false, true));
        assertTrue(g.enter(BETO, "Beto", false).startsWith("No estás en la serie"));
        // Con Decatron caído y el servidor reiniciado, siguen siendo los suyos
        web.stop(0);
        Gate again = gate(KEY, "es");
        again.open();
        assertEquals("\u00a7aHola Ana_1\nusa Launcher X", again.enter(ANA, "Ana_1", false));
        for (String odd : new String[] {"null", "[]", "\"x\"", "{\"noPass\":null}", "{\"noPass\":\" \"}"})
            assertTrue(GateList.parse(list(true, null, ANA).replaceAll("}$", ",\"messages\":" + java.util.regex.Matcher.quoteReplacement(odd) + "}")).messages().isEmpty());
        assertEquals("Ya no estás en la serie «Islas».", sinTextos().check(BETO, "Beto", false, true));
    }

    private Gate sinTextos() throws IOException {
        up();
        Gate g = gate(KEY, "es");
        g.open();
        reply = list(true, null, ANA);
        g.sync();
        return g;
    }

    @Test void siDecatronNoMandaPasesAlcanzaConEstarAceptado() throws IOException {
        Gate g = gate(KEY, "es");
        g.open();
        reply = list(true, null, ANA);
        g.sync();
        assertNull(g.enter(ANA, "Ana_1", false));
        assertNotNull(g.enter(BETO, "Ana_1", false));
    }

    @Test void serieQueNoEstaActiva() throws IOException {
        Gate g = gate(KEY, "en");
        g.open();
        reply = list(false, null);
        g.sync();
        assertTrue(g.check(ANA, "Ana_1", false, false).contains("not active"));
        assertNull(g.check(ANA, "Ana_1", true, false));
    }

    @Test void siDecatronSeCaeValeLaUltimaListaTambienTrasReiniciar() throws IOException {
        Gate g = gate(KEY, "es");
        g.open();
        reply = list(true, null, ANA);
        g.sync();
        for (int s : new int[] {500, 502, 429, 404}) { status = s; g.sync(); }
        status = 200; reply = "<html>mantenimiento</html>"; g.sync();
        reply = "{\"series\":\"Islas\",\"active\":true,\"players\":[\"roto\"]}"; g.sync();
        assertNull(g.check(ANA, "Ana_1", false, false));
        assertNotNull(g.check(BETO, "Ana_1", false, false));
        assertEquals(1, rechecks);
        assertEquals(1, log.stream().filter(l -> l.contains("no responde")).count());
        web.stop(0);
        Gate again = gate(KEY, "es");
        again.open();
        again.sync();
        assertNull(again.check(ANA, "Ana_1", false, false));
        assertNotNull(again.check(BETO, "Ana_1", false, false));
        // La copia de otra clave no sirve
        Gate other = gate("dsg_otra", "es");
        other.open();
        other.sync();
        assertNotNull(other.check(ANA, "Ana_1", false, false));
    }

    @Test void claveQueYaNoSirveCierraSinSacarANadie() throws IOException {
        Gate g = gate(KEY, "es");
        g.open();
        reply = list(true, null, ANA);
        g.sync();
        status = 401; reply = "{}";
        g.sync(); g.sync();
        assertTrue(g.check(ANA, "Ana_1", false, false).contains("no está bien configurada"));
        assertNull(g.check(ANA, "Ana_1", true, false));
        assertEquals(1, rechecks);
        assertEquals(1, log.stream().filter(l -> l.contains("ya no sirve")).count());
        status = 200; reply = list(true, null, ANA);
        g.sync();
        assertNull(g.check(ANA, "Ana_1", false, false));
    }

    @Test void sinClaveCreaElArchivoYQuedaCerrada() throws IOException {
        Gate g = new Gate(dir, host, BRAND);
        assertFalse(g.open());
        assertTrue(Files.readString(dir.resolve(GateConfig.FILE)).contains("key="));
        assertNotNull(g.check(ANA, "Ana_1", false, false));
        assertNull(g.check(ANA, "Ana_1", true, false));
        assertNotNull(Gate.denied(ANA, "Ana_1", true));
    }

    @Test void sinCuentasComprobadasNoEntraNadieNiUnAdministrador() throws IOException {
        Gate g = gate(KEY, "es");
        g.open();
        UUID fake = UUID.nameUUIDFromBytes("OfflinePlayer:Ana".getBytes(StandardCharsets.UTF_8));
        reply = list(true, null, fake);
        g.sync();
        assertTrue(g.check(fake, "Ana_1", true, false).contains("online-mode"));
        assertNotNull(g.check(null, "Ana_1", true, false));
    }

    @Test void laClaveNoViajaSinCifrarNiSaleEnElRegistro() throws IOException {
        Files.writeString(dir.resolve(GateConfig.FILE), "key=" + KEY + "\nurl=http://ejemplo.net\n");
        Gate g = new Gate(dir, host, BRAND);
        assertFalse(g.open());
        assertNotNull(g.check(ANA, "Ana_1", false, false));
        Files.writeString(dir.resolve(GateConfig.FILE), "key=" + KEY + "\n");
        assertFalse(GateConfig.load(dir, BRAND).toString().contains(KEY));
        assertTrue(log.stream().noneMatch(l -> l.contains(KEY)));
    }
}
