//! Typed slash command arguments.
use lolka_gateway::*;
use sonic_rs::JsonValueTrait;

/// A single required value. The command macro handles optionality separately.
pub trait Argument: Sized {
    /// Lolka wire type used when registering a command.
    const KIND: CommandOptionType;
    /// Return None for malformed or unavailable values.
    fn parse(value: &InteractionOption, interaction: &Interaction) -> Option<Self>;
}

/// An option that accepts either a role or a user.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mentionable(pub GenericId);

fn snowflake<T>(v: &InteractionOption) -> Option<Id<T>> {
    let raw = v.value.as_ref()?;
    let n = raw.as_u64().or_else(|| raw.as_str()?.parse().ok())?;
    (n != 0).then(|| Id::new(n))
}

macro_rules! argument {
    ($ty:ty,$kind:ident,|$v:ident,$i:ident|$body:expr) => {
        impl Argument for $ty {
            const KIND: CommandOptionType = CommandOptionType::$kind;
            fn parse($v: &InteractionOption, $i: &Interaction) -> Option<Self> {
                $body
            }
        }
    };
}
argument!(String, String, |v, _i| v.as_str().map(str::to_owned));
argument!(bool, Boolean, |v, _i| v.as_bool());
argument!(f64, Number, |v, _i| v.as_f64().filter(|x| x.is_finite()));
argument!(f32, Number, |v, _i| Some(v.as_f64()? as f32)
    .filter(|x| x.is_finite()));
macro_rules! integers {
    ($($ty:ty),*) => {
        $(argument!($ty, Integer, |v, _i| Self::try_from(v.as_i64()?).ok());)*
    };
}
integers!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize);
argument!(UserId, User, |v, _i| v
    .user_id
    .or_else(|| snowflake(v))
    .or_else(|| Some(v.user.as_ref()?.id)));
argument!(RoleId, Role, |v, _i| v.role_id.or_else(|| snowflake(v)));
argument!(ChannelId, Channel, |v, _i| v
    .channel_id
    .or_else(|| snowflake(v)));
argument!(AttachmentId, Attachment, |v, _i| v
    .attachment_id
    .or_else(|| snowflake(v)));
argument!(Mentionable, Mentionable, |v, _i| snowflake(v)
    .or_else(|| v.user_id.map(|x| Id::new(x.get())))
    .or_else(|| v.role_id.map(|x| Id::new(x.get())))
    .map(Self));
argument!(User, User, |v, i| v.user.clone().or_else(|| i
    .resolved()?
    .users
    .get(&UserId::parse(v, i)?)
    .cloned()));
argument!(Member, User, |v, i| v.member.clone().or_else(|| i
    .resolved()?
    .members
    .get(&UserId::parse(v, i)?)
    .cloned()));
argument!(Channel, Channel, |v, i| i
    .resolved()?
    .channels
    .get(&ChannelId::parse(v, i)?)
    .cloned());
argument!(Role, Role, |v, i| i
    .resolved()?
    .roles
    .get(&RoleId::parse(v, i)?)
    .cloned());
argument!(Attachment, Attachment, |v, i| {
    let data = i.resolved()?.attachments.get(&AttachmentId::parse(v, i)?)?;
    sonic_rs::from_slice(&sonic_rs::to_vec(data).ok()?).ok()
});
