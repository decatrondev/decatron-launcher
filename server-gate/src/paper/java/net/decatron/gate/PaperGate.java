package net.decatron.gate;

import java.util.List;
import java.util.Locale;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.bukkit.Bukkit;
import org.bukkit.entity.Player;
import org.bukkit.event.EventHandler;
import org.bukkit.event.EventPriority;
import org.bukkit.event.Listener;
import org.bukkit.event.player.AsyncPlayerPreLoginEvent;
import org.bukkit.plugin.java.JavaPlugin;

/** La puerta en Paper, Purpur y Spigot. Solo usa la API de Bukkit que no cambia: un mismo archivo sirve desde la 1.20.1. */
public final class PaperGate extends JavaPlugin implements Listener, Gate.Host {
    private static final Pattern VERSION = Pattern.compile("^\\d+\\.\\d+(\\.\\d+)?");

    @Override public void onEnable() {
        getServer().getPluginManager().registerEvents(this, this);
        Gate.start(getDataFolder().toPath(), this, Bukkit.getOnlineMode(), Bukkit.hasWhitelist());
    }

    @Override public void onDisable() { Gate.stop(); }

    /** Solo cierra más: lo que otro complemento ya rechazó sigue rechazado. */
    @EventHandler(priority = EventPriority.HIGHEST)
    @SuppressWarnings("deprecation") // En Paper; en Spigot es la única forma
    public void login(AsyncPlayerPreLoginEvent e) {
        if (e.getLoginResult() != AsyncPlayerPreLoginEvent.Result.ALLOWED) return;
        String why = Gate.entry(e.getUniqueId(), e.getName(), Bukkit.getOfflinePlayer(e.getUniqueId()).isOp());
        if (why != null) e.disallow(AsyncPlayerPreLoginEvent.Result.KICK_OTHER, why);
    }

    @Override public String minecraft() {
        Matcher m = VERSION.matcher(Bukkit.getBukkitVersion());
        return m.find() ? m.group() : "";
    }
    @Override public String loader() {
        String name = Bukkit.getName().toLowerCase(Locale.ROOT);
        return name.equals("craftbukkit") ? "spigot" : name;
    }
    @Override public String folder() { return "plugins/" + getName(); }
    @Override public int online() { return Bukkit.getOnlinePlayers().size(); }
    @Override public void info(String text) { getLogger().info(text); }
    @Override public void warn(String text) { getLogger().warning(text); }

    @Override public void recheck() {
        if (isEnabled()) Bukkit.getScheduler().runTask(this, this::kick);
    }

    @SuppressWarnings("deprecation")
    private void kick() {
        for (Player p : List.copyOf(Bukkit.getOnlinePlayers())) {
            String why = Gate.denied(p.getUniqueId(), p.getName(), p.isOp());
            if (why == null) continue;
            getLogger().info("Sale " + p.getName() + ": ya no esta en la serie / removed from the series");
            p.kickPlayer(why);
        }
    }
}
