package net.decatron.gate;

import com.google.gson.JsonObject;
import com.google.gson.JsonParseException;
import java.io.IOException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.time.Duration;
import java.util.UUID;

/**
 * La puerta. Pide la lista a Decatron cada pocos segundos y responde si alguien puede entrar. Ante la duda, cerrada: solo pasan los
 * administradores del servidor. Si Decatron no responde vale la última lista guardada. No conoce Minecraft: eso va en Host.
 */
public final class Gate {
    /** Lo que la puerta necesita del servidor de Minecraft. */
    public interface Host {
        String minecraft();
        String loader();
        /** Carpeta del archivo de la clave, como la ve quien administra el servidor. */
        String folder();
        int online();
        /** En el hilo del servidor: volver a mirar a los que están dentro y sacar a quien ya no puede estar. */
        void recheck();
        void info(String text);
        void warn(String text);
    }

    enum State { STARTING, NO_KEY, BAD_CONFIG, BAD_KEY, READY }

    private static volatile Gate current;
    private static volatile Thread worker;

    private final Path dir;
    private final Host host;
    private final Brand brand;
    private final HttpClient http = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(10)).followRedirects(HttpClient.Redirect.NEVER).build();
    private volatile GateConfig config = new GateConfig("", "es", "");
    private volatile State state = State.STARTING;
    private volatile GateList list;
    private boolean offline;
    private final Object bell = new Object();
    private long lastSync;

    Gate(Path dir, Host host, Brand brand) { this.dir = dir; this.host = host; this.brand = brand; }

    public static void start(Path configDir, Host host, boolean accountsVerified, boolean whitelist) {
        if (!accountsVerified) host.warn("online-mode=false: la puerta no puede saber quien es cada jugador y no deja entrar a nadie, salvo que un proxy (Velocity, BungeeCord) mande las cuentas comprobadas. / online-mode=false: nobody can join unless a proxy forwards verified accounts.");
        if (whitelist) host.warn("La lista blanca de Minecraft esta encendida y tambien rechaza a los aceptados: pon white-list=false en server.properties. / Minecraft's whitelist is on and also rejects accepted players: set white-list=false in server.properties.");
        Gate g = new Gate(configDir, host, Brand.read());
        current = g;
        if (!g.open()) return;
        Thread t = new Thread(g::loop, "decatron-gate");
        t.setDaemon(true);
        worker = t;
        t.start();
    }

    /** Al apagar o recargar: la puerta queda cerrada hasta volver a arrancar. */
    public static void stop() {
        Thread t = worker;
        if (t != null) t.interrupt();
        worker = null;
        current = null;
    }

    /** Al entrar: null = puede; si no, el mensaje que verá (con «§» para los colores). Hace falta el pase del launcher. Antes de arrancar, cerrada. */
    public static String entry(UUID id, String name, boolean admin) {
        Gate g = current;
        return g == null ? "Decatron Gate..." : g.enter(id, name, admin);
    }

    /** Lo mismo para quien ya está dentro: que se le venza el pase no lo saca. */
    public static String denied(UUID id, String name, boolean admin) {
        Gate g = current;
        return g == null ? "Decatron Gate..." : g.check(id, name, admin, true);
    }

    /** Lee la configuración y la última lista. false = no hay nada que pedir. */
    boolean open() {
        try { config = GateConfig.load(dir, brand); }
        catch (IOException e) {
            state = State.BAD_CONFIG;
            host.warn("No se pudo leer " + host.folder() + "/" + GateConfig.FILE + ": " + e.getMessage() + ". Hasta arreglarlo solo entran los administradores. / Could not read the config: only operators can join.");
            return false;
        }
        if (!config.hasKey()) {
            state = State.NO_KEY;
            host.warn("Falta la clave en " + host.folder() + "/" + GateConfig.FILE + ". Hasta ponerla solo entran los administradores. / The key is missing: only operators can join.");
            return false;
        }
        list = GateList.load(dir, config.key());
        if (list != null) state = State.READY;
        return true;
    }

    private void loop() {
        while (true) {
            sync();
            GateList l = list;
            synchronized (bell) {
                lastSync = System.nanoTime();
                try { bell.wait(1000L * (state == State.BAD_KEY ? 60 : l == null ? 20 : l.pollSeconds())); }
                catch (InterruptedException e) { return; }
            }
        }
    }

    /** Alguien llegó sin pase: puede que acabe de pulsar «Jugar». Se pregunta ya, como mucho cada 3 segundos. */
    private void hurry() {
        synchronized (bell) { if (System.nanoTime() - lastSync > 3_000_000_000L) bell.notifyAll(); }
    }

    /** Una vuelta: pide la lista y, si llegó, revisa a los que están dentro. */
    void sync() {
        try {
            JsonObject body = new JsonObject();
            body.addProperty("mod", brand.version());
            body.addProperty("minecraft", host.minecraft());
            body.addProperty("loader", host.loader());
            body.addProperty("online", host.online());
            HttpResponse<String> res = http.send(HttpRequest.newBuilder(URI.create(config.url() + "/api/series-gate/sync"))
                    .timeout(Duration.ofSeconds(15)).header("Authorization", "Bearer " + config.key()).header("Content-Type", "application/json")
                    .header("User-Agent", "decatron-gate/" + brand.version()).POST(HttpRequest.BodyPublishers.ofString(body.toString())).build(),
                    HttpResponse.BodyHandlers.ofString(StandardCharsets.UTF_8));
            if (res.statusCode() == 401) {
                // La clave se cambió o la serie se borró: no entra nadie más. A los que ya juegan no se les corta.
                if (state != State.BAD_KEY) host.warn("La clave ya no sirve. Crea otra en el panel y ponla en " + host.folder() + "/" + GateConfig.FILE + ". / The key no longer works: create a new one in the dashboard.");
                state = State.BAD_KEY;
                return;
            }
            if (res.statusCode() != 200) throw new IOException("HTTP " + res.statusCode());
            GateList fresh = GateList.parse(res.body());
            GateList before = list;
            boolean news = state != State.READY || offline || !fresh.sameAs(before);
            boolean save = news || !fresh.equals(before);
            list = fresh;
            state = State.READY;
            offline = false;
            if (news) {
                host.info("Serie «" + fresh.series() + "»: " + (fresh.active() ? fresh.players().size() + " jugadores aceptados / accepted players" : "no está activa, solo entran los administradores / not active, operators only"));
            }
            if (save) {
                try { fresh.save(dir, config.key()); }
                catch (IOException e) { host.warn("No se pudo guardar la lista: " + e.getMessage()); }
            }
            host.recheck();
        } catch (IOException | JsonParseException e) {
            if (!offline) host.warn(brand.org() + " no responde (" + (e.getMessage() == null ? e.getClass().getSimpleName() : e.getMessage()) + "). "
                    + (list == null ? "Sin lista guardada: solo entran los administradores. / No saved list: operators only." : "Se usa la última lista. / Using the last list."));
            offline = true;
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        } catch (RuntimeException e) {
            // Nada de aquí puede tumbar el hilo: la lista dejaría de actualizarse en silencio
            host.warn("Error inesperado: " + e);
        }
    }

    String enter(UUID id, String name, boolean admin) {
        String why = check(id, name, admin, false);
        if (why != null || admin) return why;
        GateList l = list;
        if (l == null || l.hasPass(id)) return null;
        hurry();
        return own(l, "noPass", name, text("Esta serie se juega desde " + brand.launcher() + ".\nÁbrelo, entra a «" + l.series() + "» y pulsa «Jugar».\n\n¿Ya lo hiciste? Prueba otra vez en unos segundos.",
                "This series is played from " + brand.launcher() + ".\nOpen it, go to “" + l.series() + "” and press “Play”.\n\nAlready did? Try again in a few seconds."));
    }

    /** «inside»: ya estaba jugando. */
    String check(UUID id, String name, boolean admin, boolean inside) {
        // Con online-mode=false cualquiera puede decir que es otra persona, también un administrador
        if (id == null || id.version() != 4) return text("Este servidor no comprueba las cuentas de Minecraft (online-mode=false).\nAvísale a quien lo administra.",
                "This server does not verify Minecraft accounts (online-mode=false).\nTell whoever runs it.");
        if (admin) return null;
        GateList l = list;
        return switch (state) {
            case NO_KEY, BAD_CONFIG, BAD_KEY -> text("La puerta de este servidor no está bien configurada.\nAvísale a quien lo administra.", "This server's gate is not set up correctly.\nTell whoever runs it.");
            case STARTING -> text("El servidor está arrancando.\nVuelve a intentarlo en un minuto.", "The server is starting.\nTry again in a minute.");
            case READY -> !l.active() ? own(l, "inactive", name, text("La serie «" + l.series() + "» no está activa ahora.", "The series “" + l.series() + "” is not active right now."))
                    : l.players().contains(id) ? null
                    : inside ? own(l, "removed", name, text("Ya no estás en la serie «" + l.series() + "».", "You are no longer in the series “" + l.series() + "”."))
                    : own(l, "notMember", name, text("No estás en la serie «" + l.series() + "».\n", "You are not in the series “" + l.series() + "”.\n") + (l.code() == null
                            ? text("Pídele el código al streamer y solicita entrar desde " + brand.launcher() + ".", "Ask the streamer for the code and request to join from " + brand.launcher() + ".")
                            : text("Solicita entrar desde " + brand.launcher() + " con el código " + l.code() + ".", "Request to join from " + brand.launcher() + " with the code " + l.code() + ".")));
        };
    }

    /** El texto que escribió el streamer, o el de fábrica si no escribió ninguno. */
    private String own(GateList l, String which, String name, String factory) {
        String t = l.messages().get(which);
        return t == null ? factory : t.replace("{launcher}", brand.launcher()).replace("{player}", name == null ? "" : name);
    }

    private String text(String es, String en) { return config.language().equals("en") ? en : es; }
}
