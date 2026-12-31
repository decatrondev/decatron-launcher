package net.decatron.gate;

import java.nio.file.Path;
import net.fabricmc.loader.api.FabricLoader;

final class Platform {
    static final String LOADER = "fabric";
    static Path config() { return FabricLoader.getInstance().getConfigDir(); }
    private Platform() {}
}
