import com.mojang.authlib.GameProfile;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.Unpooled;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.util.List;
import java.util.UUID;

// Compile against either official dedicated server JAR (1.8.8 or 1.8.9).
public class RoomPacketReference {
    private static void emit(int packetId, Object packet) throws Exception {
        ByteBuf bytes = Unpooled.buffer();
        bytes.writeByte(packetId);
        Class<?> buf = Class.forName("em");
        packet.getClass().getMethod("b", buf).invoke(packet, buf.getConstructor(ByteBuf.class).newInstance(bytes));
        while (bytes.isReadable()) System.out.printf("%02x", bytes.readUnsignedByte());
        System.out.println();
    }

    @SuppressWarnings({"unchecked", "rawtypes"})
    public static void main(String[] args) throws Exception {
        emit(0x13, Class.forName("hb").getConstructor(int[].class).newInstance((Object)new int[]{1,128,300,-1}));
        Class<?> info = Class.forName("gz");
        Object packet = info.newInstance();
        Field action = info.getDeclaredField("a");
        action.setAccessible(true);
        action.set(packet, Enum.valueOf((Class)action.getType(),"ADD_PLAYER"));
        Field rows = info.getDeclaredField("b");
        rows.setAccessible(true);
        List entries = (List)rows.get(packet);
        Constructor<?> entry = Class.forName("gz$b").getConstructors()[0];
        for (int i = 0; i < 2; ++i) {
            GameProfile profile = new GameProfile(new UUID(0,i+1), i == 0 ? "A" : "Bee");
            Object mode = Enum.valueOf((Class)entry.getParameterTypes()[3],i == 0 ? "SURVIVAL" : "SPECTATOR");
            entries.add(entry.newInstance(packet,profile,0,mode,null));
        }
        emit(0x38, packet);
    }
}
