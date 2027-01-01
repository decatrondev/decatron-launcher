package net.decatron.look.mixin;

import net.decatron.look.*;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.*;
import org.spongepowered.asm.mixin.*;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.*;

import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.client.multiplayer.resolver.ServerAddress;
import net.minecraft.network.chat.Component;

/** El menú principal: los botones y el logo del juego siguen; se agregan la serie y volver a su servidor. */
@Mixin(TitleScreen.class)
abstract class TitleScreenMixin extends Screen {
    private TitleScreenMixin() { super(null); }

    @Inject(method = "init", at = @At("TAIL"))
    private void decatronLook$back(CallbackInfo ci) {
        String address = Server.address;
        if (Look.get() == null || address == null || !minecraft.allowsMultiplayer()) return;
        boolean es = minecraft.options.languageCode.startsWith("es");
        addRenderableWidget(Button.builder(Component.literal(es ? "Volver a la serie" : "Back to the series"), b -> {
            ServerData data = new ServerData(Look.get().name, address, ServerData.Type.OTHER);
            ConnectScreen.startConnecting(this, minecraft, ServerAddress.parseString(address), data, false, null);
        }).bounds(width / 2 - 100, height / 4 + 24, 200, 20).build());
    }

    @Inject(method = "extractRenderState", at = @At("TAIL"))
    private void decatronLook$line(GuiGraphicsExtractor g, CallbackInfo ci) {
        Draw.line(g, font, -1, 18, 24, width / 2 - 20);
    }
}
