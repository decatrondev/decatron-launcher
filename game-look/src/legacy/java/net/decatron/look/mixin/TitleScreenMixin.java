package net.decatron.look.mixin;

import net.decatron.look.*;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.screens.*;
import net.minecraft.network.chat.Component;
import org.spongepowered.asm.mixin.*;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.*;

import net.minecraft.client.gui.components.Button;

/** El menú principal sin diseño: los botones y el logo del juego siguen y se agregan la serie y volver a su servidor. */
@Mixin(TitleScreen.class)
abstract class TitleScreenMixin extends Screen {
    private TitleScreenMixin() { super(null); }

    @Inject(method = "init", at = @At("TAIL"))
    private void decatronLook$back(CallbackInfo ci) {
        String address = Server.address;
        if (Look.get() == null || Stage.has(Design.Scene.MENU) || address == null || !minecraft.allowsMultiplayer()) return;
        boolean es = minecraft.options.languageCode.startsWith("es");
        addRenderableWidget(Button.builder(Component.literal(es ? "Volver a la serie" : "Back to the series"), b -> Game.connect(this, Look.get().name, address)).bounds(width / 2 - 100, height / 4 + 24, 200, 20).build());
    }

    @Inject(method = "render", at = @At("TAIL"))
    private void decatronLook$line(GuiGraphics g, int mouseX, int mouseY, float partial, CallbackInfo ci) {
        if (!Stage.has(Design.Scene.MENU)) Draw.line(new Canvas(g), font, -1, 18, 24, width / 2 - 20);
    }
}
