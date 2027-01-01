package net.decatron.look.mixin;

import net.decatron.look.*;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.*;
import org.spongepowered.asm.mixin.*;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.*;

import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.components.LogoRenderer;
import net.minecraft.client.gui.components.SplashRenderer;
import net.minecraft.client.resources.language.I18n;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.client.multiplayer.resolver.ServerAddress;
import net.minecraft.network.chat.Component;

/** El menú principal. Sin diseño, los botones y el logo del juego siguen y se agregan la serie y volver a su servidor. */
@Mixin(TitleScreen.class)
abstract class TitleScreenMixin extends Screen {
    private TitleScreenMixin() { super(null); }

    @Inject(method = "init", at = @At("TAIL"))
    private void decatronLook$back(CallbackInfo ci) {
        String address = Server.address;
        if (Look.get() == null || Stage.has(Design.Scene.MENU) || address == null || !minecraft.allowsMultiplayer()) return;
        boolean es = minecraft.options.languageCode.startsWith("es");
        addRenderableWidget(Button.builder(Component.literal(es ? "Volver a la serie" : "Back to the series"), b -> {
            ServerData data = new ServerData(Look.get().name, address, ServerData.Type.OTHER);
            ConnectScreen.startConnecting(this, minecraft, ServerAddress.parseString(address), data, false, null);
        }).bounds(width / 2 - 100, height / 4 + 24, 200, 20).build());
    }

    @Inject(method = "extractRenderState", at = @At("TAIL"))
    private void decatronLook$line(GuiGraphicsExtractor g, CallbackInfo ci) {
        if (!Stage.has(Design.Scene.MENU)) Draw.line(g, font, -1, 18, 24, width / 2 - 20);
    }

    // Con diseño: el logo y la frase amarilla no van; la versión y los avisos los muestra una parte fija

    @Redirect(method = "extractRenderState", at = @At(value = "INVOKE", target = "Lnet/minecraft/client/gui/components/LogoRenderer;extractRenderState(Lnet/minecraft/client/gui/GuiGraphicsExtractor;IF)V"))
    private void decatronLook$logo(LogoRenderer logo, GuiGraphicsExtractor g, int width, float alpha) {
        if (!Stage.has(Design.Scene.MENU)) logo.extractRenderState(g, width, alpha);
    }

    @Redirect(method = "extractRenderState", at = @At(value = "INVOKE", target = "Lnet/minecraft/client/gui/components/SplashRenderer;extractRenderState(Lnet/minecraft/client/gui/GuiGraphicsExtractor;ILnet/minecraft/client/gui/Font;F)V"))
    private void decatronLook$splash(SplashRenderer splash, GuiGraphicsExtractor g, int width, Font font, float alpha) {
        if (!Stage.has(Design.Scene.MENU)) splash.extractRenderState(g, width, font, alpha);
    }

    @Redirect(method = "extractRenderState", at = @At(value = "INVOKE", target = "Lcom/mojang/realmsclient/gui/screens/RealmsNotificationsScreen;extractRenderState(Lnet/minecraft/client/gui/GuiGraphicsExtractor;)V"))
    private void decatronLook$realms(com.mojang.realmsclient.gui.screens.RealmsNotificationsScreen realms, GuiGraphicsExtractor g) {
        if (!Stage.has(Design.Scene.MENU)) realms.extractRenderState(g);
    }

    @Redirect(method = "extractRenderState", at = @At(value = "INVOKE", target = "Lnet/minecraft/client/gui/GuiGraphicsExtractor;text(Lnet/minecraft/client/gui/Font;Ljava/lang/String;III)V"))
    private void decatronLook$version(GuiGraphicsExtractor g, Font font, String text, int x, int y, int color) {
        Stage s = ((Stage.Owner) this).decatronLook$stage();
        if (s != null) s.version(text + ". " + I18n.get("title.credits")); else g.text(font, text, x, y, color);
    }
}
