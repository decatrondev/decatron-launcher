package net.decatron.look;

import static org.junit.jupiter.api.Assertions.*;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class DesignTest {
    private static Design.Page page(Design.Scene s, String body) { return Design.parse("{\"v\":1,\"screens\":{\"" + s.name().toLowerCase() + "\":{" + body + "}}}").page(s); }
    private static Design.Part first(String part) { return page(Design.Scene.PAUSE, "\"parts\":[" + part + "]").parts().get(0); }

    @Test void leeLasPartes() {
        Design.Part p = first("{\"type\":\"button\",\"x\":130,\"y\":420,\"w\":520,\"h\":124,\"text\":{\"es\":\"Jugar en {name}\",\"en\":\"Play\"},\"fill\":\"#4d7dff\",\"style\":\"line\",\"act\":\"play\"}");
        assertEquals(Design.Type.BUTTON, p.type());
        assertEquals(0x4D7DFF, p.fill());
        assertEquals(Design.Style.LINE, p.style());
        assertEquals("Jugar en Deca", p.text().get("es_mx", "Deca"));
        assertEquals("Play", p.text().get("fr_fr", "Deca"));
        assertEquals("DECA", first("{\"type\":\"text\",\"text\":\"{NAME}\"}").text().get("es_es", "Deca"));
    }

    @Test void loQueElJuegoNecesitaSiempreEsta() {
        assertEquals(List.of(Design.Type.MOJANG, Design.Type.BAR), page(Design.Scene.LOADING, "\"parts\":[]").parts().stream().map(Design.Part::type).toList());
        assertEquals("status", page(Design.Scene.CONNECTING, "").parts().get(0).bind());
        assertEquals("version", page(Design.Scene.MENU, "").parts().get(0).bind());
        assertEquals("reason", page(Design.Scene.DISCONNECTED, "\"parts\":[{\"type\":\"text\",\"bind\":\"reason\",\"on\":false}]").parts().get(0).bind());
    }

    @Test void nadaSaleDeLaCarpetaNiDeLaPantalla() {
        for (String src : List.of("../a.png", "/etc/a.png", "a/b.png", "a.webp", "C:a.png"))
            assertTrue(page(Design.Scene.PAUSE, "\"parts\":[{\"type\":\"image\",\"src\":\"" + src + "\"}]").parts().isEmpty(), src);
        for (String url : List.of("http://a.b", "file:///etc/passwd", "javascript:alert(1)", "https://a b"))
            assertTrue(page(Design.Scene.PAUSE, "\"parts\":[{\"type\":\"social\",\"items\":[{\"text\":\"a\",\"url\":\"" + url + "\"}]}]").parts().isEmpty(), url);
        Design.Part p = first("{\"type\":\"text\",\"x\":99999,\"y\":1e30,\"w\":-5,\"h\":99999,\"size\":1e9,\"text\":\"a§cb\"}");
        assertTrue(p.x() < 1920 && p.y() < 1080 && p.w() >= 20 && p.h() <= 1080 && p.size() <= 400);
        assertEquals("acb", p.text().get("es", ""));
    }

    private static final String BOUND = "{\"v\":1,\"screens\":{\"pause\":{\"parts\":["
        + "{\"type\":\"text\",\"bind\":\"server\",\"text\":{\"es\":\"Hola\"}},"
        + "{\"type\":\"panel\",\"bind\":\"news\",\"items\":[{\"text\":{\"es\":\"Noticias\"},\"size\":24},{\"text\":{\"es\":\"vieja\"},\"size\":34,\"bold\":true},{\"text\":{\"es\":\"vieja\"},\"size\":26}]},"
        + "{\"type\":\"panel\",\"bind\":\"rules\",\"items\":[{\"text\":{\"es\":\" \"}},{\"text\":{},\"size\":20}]},"
        + "{\"type\":\"social\",\"bind\":\"links\",\"items\":[]},{\"type\":\"text\",\"bind\":\"news\",\"text\":{\"es\":\"ajeno\"}}]}}}";
    private static List<Design.Part> bound(String live, boolean old) { return Design.parseSafe(BOUND, live, old).page(Design.Scene.PAUSE).parts(); }
    private static List<String> texts(Design.Part p) { return p.items().stream().map(i -> i.text().get("es_es", "")).toList(); }

    @Test void losDatosEnVivoVanEnSuLugar() {
        String live = "{\"server\":[{\"text\":{\"es\":\"24 jugando\"}}],\"news\":[{\"text\":{\"es\":\"Hoy\"}},{\"text\":{\"es\":\"A las 20\"}}],"
            + "\"rules\":[{\"text\":{\"es\":\"Uno\"}},{\"text\":{\"es\":\"Dos\"}}],\"links\":[{\"text\":{\"es\":\"Kick\"},\"url\":\"https://kick.com/a\"},{\"text\":{\"es\":\"Mal\"},\"url\":\"file:///a\"}]}";
        List<Design.Part> p = bound(live, false);
        assertEquals("24 jugando", p.get(0).text().get("es", ""));
        assertEquals("", p.get(0).bind());
        assertEquals(List.of("Noticias", "Hoy", "A las 20"), texts(p.get(1)));
        assertEquals(List.of(24f, 34f, 26f), p.get(1).items().stream().map(Design.Item::size).toList());
        assertTrue(p.get(1).items().get(1).bold());
        assertEquals(List.of("Uno", "Dos"), texts(p.get(2)), "el encabezado vacío no ocupa lugar");
        assertEquals(20, p.get(2).items().get(1).size());
        assertEquals(List.of("Kick"), texts(p.get(3)), "solo páginas https");
        assertEquals("Hola", bound(live, true).get(0).text().get("es", ""), "el servidor de hace rato no se muestra");
        assertEquals(5, bound(live, true).size());
        // Sin datos, o rotos: el texto escrito se queda y lo demás no sale
        for (String bad : new String[] {null, "", "[]", "{\"news\":5,\"rules\":[7],\"links\":{}}", "{", "[".repeat(50000)})
            assertEquals(List.of("Hola", "ajeno"), bound(bad, false).stream().map(x -> x.text().get("es", "")).toList(), String.valueOf(bad).length() > 50 ? "anidado" : bad);
        assertEquals(2, bound("{\"server\":[{}],\"news\":[{\"text\":null}]}", false).stream().filter(x -> x.type() == Design.Type.TEXT).count());
    }

    @Test void losDatosEnVivoSeVuelvenALeer(@TempDir Path dir) throws Exception {
        Files.writeString(dir.resolve("look.properties"), "name=Deca");
        Files.writeString(dir.resolve("design.json"), BOUND);
        Path live = dir.resolve("live.json");
        Look l = Look.open(dir.toString());
        Design none = l.design();
        assertEquals(2, none.page(Design.Scene.PAUSE).parts().size());
        long now = System.currentTimeMillis();
        String data = "{\"server\":[{\"text\":{\"es\":\"3 jugando\"}}]}";
        Files.writeString(live, data);
        Files.setLastModifiedTime(live, java.nio.file.attribute.FileTime.fromMillis(now));
        l.refresh(now + 1);
        Design three = l.current();
        assertEquals("3 jugando", three.page(Design.Scene.PAUSE).parts().get(0).text().get("es", ""));
        // Lo mismo escrito otra vez no rehace nada
        Files.setLastModifiedTime(live, java.nio.file.attribute.FileTime.fromMillis(now + 60_000));
        l.refresh(now + 60_001);
        assertSame(three, l.current());
        // Nadie lo renovó: ya no se sabe
        l.refresh(now + 60_000 + Look.OLD_AFTER + 1);
        assertEquals("Hola", page(l).text().get("es", ""));
        Files.setLastModifiedTime(live, java.nio.file.attribute.FileTime.fromMillis(now + 900_000));
        l.refresh(now + 900_001);
        assertEquals("3 jugando", page(l).text().get("es", ""));
    }

    private static final java.time.ZoneId LIMA = java.time.ZoneId.of("America/Lima");
    private static long at(String utc) { return java.time.Instant.parse(utc).toEpochMilli(); }

    @Test void elProximoEventoSeEscribeEnLaHoraDeCadaEquipo() {
        long start = at("2027-01-10T01:00:00Z");
        String[][] all = {
            {"2027-01-10T01:00:00Z", "En curso", "Happening now"},
            {"2027-01-10T00:59:50Z", "Hoy, 20:00 · en 1 min", "Today, 8:00 PM · in 1 min"},
            {"2027-01-10T00:35:00Z", "Hoy, 20:00 · en 25 min", "Today, 8:00 PM · in 25 min"},
            {"2027-01-09T22:00:00Z", "Hoy, 20:00 · en 3 h", "Today, 8:00 PM · in 3 h"},
            {"2027-01-09T06:00:00Z", "Hoy, 20:00", "Today, 8:00 PM"},
            {"2027-01-09T04:00:00Z", "Mañana, 20:00", "Tomorrow, 8:00 PM"},
            {"2027-01-05T04:00:00Z", "Sábado 9 de enero, 20:00", "Saturday, January 9, 8:00 PM"},
        };
        for (String[] x : all) {
            assertEquals(x[1], Soon.when(start, at(x[0]), LIMA, true).replace('\u202f', ' '));
            assertEquals(x[2], Soon.when(start, at(x[0]), LIMA, false).replace('\u202f', ' '));
        }
        assertEquals("Hoy, 2:00 · en 25 min", Soon.when(start, at("2027-01-10T00:35:00Z"), java.time.ZoneId.of("Europe/Madrid"), true));
    }

    private static final String EVENTS = "{\"rules\":[{\"text\":{\"es\":\"Uno\"}}],\"event\":[{\"text\":{\"es\":\"Roto\"}},7,{\"text\":{\"es\":\"Episodio 3\"},\"at\":\"2027-01-10T01:00:00Z\",\"end\":\"2027-01-10T03:00:00Z\"},"
        + "{\"text\":{\"es\":\"Episodio 4\"},\"at\":\"2027-01-17T01:00:00Z\",\"end\":\"2027-01-17T03:00:00Z\"}]}";

    @Test void alTerminarUnEventoSigueElOtroYSinNingunoNoHayRecuadro() {
        String box = "{\"v\":1,\"screens\":{\"pause\":{\"parts\":[{\"type\":\"panel\",\"bind\":\"event\",\"items\":[{\"text\":{\"es\":\"Próximo evento\"}},{\"size\":34},{\"size\":20}]}]}}}";
        java.util.function.Function<String, List<Design.Part>> see = now -> Design.parseSafe(box, Soon.write(EVENTS, at(now), LIMA), true).page(Design.Scene.PAUSE).parts();
        assertEquals(List.of("Próximo evento", "Episodio 3", "Hoy, 20:00 · en 25 min"), texts(see.apply("2027-01-10T00:35:00Z").get(0)));
        assertEquals(List.of(34f, 20f), see.apply("2027-01-10T00:35:00Z").get(0).items().stream().skip(1).map(Design.Item::size).toList());
        assertEquals("En curso", texts(see.apply("2027-01-10T02:59:00Z").get(0)).get(2));
        assertEquals("Episodio 4", texts(see.apply("2027-01-10T03:00:00Z").get(0)).get(1));
        assertEquals(List.of(), see.apply("2027-01-17T03:00:00Z"));
        // Lo demás queda igual, y lo roto también
        assertTrue(Soon.write(EVENTS, at("2027-02-01T00:00:00Z"), LIMA).contains("Uno"));
        for (String bad : new String[] {null, "", "{\"event\"", "{\"event\":5}", "{\"news\":[]}"}) assertEquals(List.of(), Design.parseSafe(box, Soon.write(bad, 0, LIMA), false).page(Design.Scene.PAUSE).parts());
    }

    @Test void loQueFaltaBajaSoloSinQueElLauncherEscriba(@TempDir Path dir) throws Exception {
        Files.writeString(dir.resolve("look.properties"), "name=Deca");
        Files.writeString(dir.resolve("design.json"), BOUND.replace("\"rules\"", "\"event\""));
        Files.writeString(dir.resolve("live.json"), EVENTS);
        Look l = Look.open(dir.toString());
        l.refresh(at("2027-01-10T00:35:00Z"));
        Design before = l.current();
        l.refresh(at("2027-01-10T00:35:05Z"));
        assertSame(before, l.current());
        l.refresh(at("2027-01-10T00:36:00Z"));
        assertNotSame(before, l.current());
    }

    private static Design.Part page(Look l) { return l.current().page(Design.Scene.PAUSE).parts().get(0); }

    @Test void losDatosRarosNoRompen(@TempDir Path dir) throws Exception {
        assertNull(Design.open(dir));
        for (String bad : List.of("", "[]", "{", "{\"v\":2}", "{\"v\":1}", "{\"v\":1,\"screens\":[]}", "[".repeat(50000))) {
            Files.writeString(dir.resolve("design.json"), bad);
            assertNull(Design.open(dir), bad.length() > 30 ? "anidado" : bad);
        }
        Files.writeString(dir.resolve("design.json"), " ".repeat(300_000));
        assertNull(Design.open(dir));
        assertEquals(60, page(Design.Scene.PAUSE, "\"background\":5,\"parts\":[7,null,{\"type\":\"nada\"},{\"type\":\"text\",\"x\":\"a\",\"text\":[1]}" + ",{\"type\":\"text\"}".repeat(200) + "]").parts().size(), 3);
    }

    @Test void elFondoComunSePuedeCambiarEnUnaPantalla() {
        Design d = Design.parse("{\"v\":1,\"background\":{\"color\":\"#010203\",\"layers\":[{\"src\":\"a.png\"}]},\"screens\":{\"menu\":{},\"connecting\":{\"background\":{\"color\":null,\"layers\":null}},\"pause\":{\"background\":{\"layers\":[],\"shade\":60}}}}");
        assertEquals("a.png", d.page(Design.Scene.MENU).back().layers().get(0).src());
        assertEquals(1, d.page(Design.Scene.CONNECTING).back().layers().size());
        assertEquals(0, d.page(Design.Scene.PAUSE).back().layers().size());
        assertEquals(.6f, d.page(Design.Scene.PAUSE).back().shade(), .001);
        assertEquals(0x010203, d.page(Design.Scene.PAUSE).back().color());
        assertNull(d.page(Design.Scene.LOADING));
    }

    @Test void laMusicaTraeSuBotonYSinEllaNoHay() {
        String menu = "\"screens\":{\"menu\":{\"parts\":[%s]}}}", own = "{\"type\":\"button\",\"act\":\"music\",\"x\":10,\"y\":10}";
        Design d = Design.parse("{\"v\":1,\"music\":{\"src\":\"game-a.ogg\",\"volume\":50,\"screens\":[\"menu\",\"loading\",\"otra\",3]}," + menu.formatted(""));
        assertEquals(.5f, d.song().volume(), .001);
        assertEquals(java.util.Set.of(Design.Scene.MENU), d.song().scenes());
        assertEquals(1, d.page(Design.Scene.MENU).parts().stream().filter(p -> p.act().equals("music")).count());
        d = Design.parse("{\"v\":1,\"music\":{\"src\":\"game-a.ogg\",\"volume\":900}," + menu.formatted(own));
        assertEquals(1f, d.song().volume());
        assertEquals(List.of(10), d.page(Design.Scene.MENU).parts().stream().filter(p -> p.act().equals("music")).map(Design.Part::x).toList());
        for (String bad : new String[] {"../a.ogg", "a.png", "", "a/b.ogg"}) {
            d = Design.parse("{\"v\":1,\"music\":{\"src\":\"" + bad + "\"}," + menu.formatted(own));
            assertNull(d.song(), bad);
            assertTrue(d.page(Design.Scene.MENU).parts().stream().noneMatch(p -> p.act().equals("music")), bad);
        }
    }

    @Test void elMovimientoNoSaleDeRango() {
        float[] p = new float[4];
        for (long ms : new long[] {0, 1, 999, 86_400_000L, 40L * 86_400_000}) {
            assertTrue(Motion.zoom(ms) >= 1 && Motion.zoom(ms) <= 1.0901);
            for (Motion.Particles k : Motion.Particles.values()) for (int i = 0; i < Motion.PARTICLES; i++) {
                Motion.particle(k, i, ms, p);
                assertTrue(p[0] > -30 && p[0] < 1950 && p[1] >= -15 && p[1] <= 1086 && p[3] >= -.001 && p[3] <= 1, k + " " + i + " " + ms);
            }
        }
        assertEquals(1, Motion.alpha(Design.Anim.FADE, 800, 0));
        assertEquals(0, Motion.alpha(Design.Anim.FADE, 50, 1));
        assertEquals(-90, Motion.slide(Design.Anim.SLIDE, 0, 0));
        assertEquals(0, Motion.slide(Design.Anim.SLIDE, 700, 0), .001);
        assertEquals(2, Motion.frame(4, 100, 250 + 400));
    }

    // Cada letra mide la mitad de su tamaño
    private static final Lines.Measure HALF = (f, size, s) -> s.codePointCount(0, s.length()) * size / 2;
    private static Lines.Paragraph para(float size, Lines.Run... runs) { return new Lines.Paragraph(List.of(runs), new Lines.Font("Inter", false), size, 1, 0); }
    private static String text(Lines.Line l) { StringBuilder b = new StringBuilder(); l.runs().forEach(r -> b.append(r.text())); return b.toString(); }

    @Test void parteLosRenglonesYConservaLosColores() {
        Lines.Block b = Lines.fit(List.of(para(20, new Lines.Run("uno dos ", 1), new Lines.Run("tres", 2))), 80, 100, true, HALF);
        assertEquals(List.of("uno dos", "tres"), b.lines().stream().map(DesignTest::text).toList());
        assertEquals(2, b.lines().get(1).runs().get(0).color());
        assertEquals(20, b.lines().get(0).size());
        assertEquals(List.of("a", "", "b"), Lines.fit(List.of(para(20, new Lines.Run("a\n\nb", 1))), 80, 100, true, HALF).lines().stream().map(DesignTest::text).toList());
    }

    @Test void siNoEntraSeAchicaPeroNoSeCorta() {
        Lines.Block b = Lines.fit(List.of(para(100, new Lines.Run("Supercalifragilistico", 1))), 400, 110, true, HALF);
        assertEquals(1, b.lines().size());
        assertTrue(b.width() <= 400.5);
        String larga = "x".repeat(300);
        b = Lines.fit(List.of(para(40, new Lines.Run(larga, 1))), 200, 50, true, HALF);
        assertEquals(larga, String.join("", b.lines().stream().map(DesignTest::text).toList()));
        assertTrue(b.width() <= 200.5);
        assertEquals(1, Lines.fit(List.of(para(40, new Lines.Run("Un jugador y más", 1))), 100, 50, false, HALF).lines().size());
    }
}
