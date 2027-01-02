package net.decatron.look;

import static org.junit.jupiter.api.Assertions.*;

import java.nio.ByteBuffer;
import java.nio.file.Files;
import java.nio.file.Path;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class LookTest {
    @TempDir Path dir;

    private void png(String name, int w, int h) throws Exception {
        Files.write(dir.resolve(name), ByteBuffer.allocate(33).putLong(0x89504E470D0A1A0AL).putInt(13).putInt(0x49484452).putInt(w).putInt(h).array());
    }

    @Test void leeLoQueDejaElLauncher() throws Exception {
        Files.writeString(dir.resolve("look.properties"), "name=Año §cDeca\naccent=#33AAff\n");
        png("logo.png", 128, 64); png("background.png", 9000, 10);
        Look l = Look.open(dir.toString());
        assertEquals("Año cDeca", l.name);
        assertEquals(0x33AAFF, l.accent);
        assertEquals(64, l.logo.height());
        assertNull(l.background, "demasiado grande");
        assertEquals("Minecraft 1 · Año cDeca", l.title("Minecraft 1"));
    }

    @Test void sinDatosBuenosNoHayAspecto() throws Exception {
        assertNull(Look.open(null));
        assertNull(Look.open(" "));
        assertNull(Look.open(dir.toString()));
        Files.writeString(dir.resolve("look.properties"), "name=\\u12\n");
        assertNull(Look.open(dir.toString()));
        Files.writeString(dir.resolve("look.properties"), "name= \naccent=rojo\n");
        assertNull(Look.open(dir.toString()));
        Files.writeString(dir.resolve("look.properties"), "name=a\naccent=rojo\n");
        Files.writeString(dir.resolve("logo.png"), "no es una imagen");
        Look l = Look.open(dir.toString());
        assertEquals(-1, l.accent);
        assertNull(l.logo);
    }

    @Test void laImagenLlenaSinDeformarse() {
        assertArrayEquals(new float[] {.25f, .75f, 0, 1}, Look.cover(new Look.Image(dir, 200, 100), 100, 100));
        assertArrayEquals(new float[] {0, 1, .25f, .75f}, Look.cover(new Look.Image(dir, 100, 100), 200, 100));
        assertArrayEquals(new int[] {40, 20}, Look.fit(new Look.Image(dir, 200, 100), 40));
    }

    @Test void losFondosClarosSeOscurecen() {
        assertEquals(.67f, Look.shade(1, false), .001f);
        assertEquals(0, Look.shade(.2f, false));
        assertEquals(.35f, Look.shade(.2f, true));
        assertEquals(0, Look.shade(0, false));
        for (float b = .05f; b <= 1; b += .05f) assertTrue(b * (1 - Look.shade(b, false)) <= .331f);
    }

    @Test void cualquierColorSeLee() {
        for (int c : new int[] {0, 0xFFFFFF, 0xFFFF00, 0x0000FF, 0xFF0000, 0x00FF00, 0x777777, 0x33AAFF}) {
            assertTrue(Colors.contrast(Colors.backdrop(c), 0xFFFFFF) >= 9, Integer.toHexString(c));
            assertTrue(Colors.contrast(Colors.backdrop(c), Colors.bar(c)) >= 4.5, Integer.toHexString(c));
        }
    }

    @Test void elSilencioSeRecuerda(@TempDir Path d) throws Exception {
        Files.writeString(d.resolve("look.properties"), "name=Islas");
        Files.writeString(d.resolve("design.json"), "{\"v\":1,\"music\":{\"src\":\"game-a.ogg\"},\"screens\":{\"menu\":{}}}");
        assertNull(Look.open(d.toString()).song());
        Files.writeString(d.resolve("game-a.ogg"), "no es música");
        assertNull(Look.open(d.toString()).song());
        Files.writeString(d.resolve("game-a.ogg"), "OggS...");
        Look l = Look.open(d.toString());
        assertNotNull(l.song());
        assertFalse(l.silent());
        l.silence(true);
        assertTrue(Look.open(d.toString()).silent());
        l.silence(false);
        assertFalse(Look.open(d.toString()).silent());
    }
}
