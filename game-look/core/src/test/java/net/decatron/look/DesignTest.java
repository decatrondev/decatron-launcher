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
