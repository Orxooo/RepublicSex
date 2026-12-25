import {
  ArrowLeftIcon, ArrowSquareInIcon, ArrowsClockwiseIcon, ArrowsInIcon, ArrowsOutIcon,
  BroomIcon, BrowsersIcon, CaretDownIcon, CaretRightIcon, CaretUpIcon, ChatCircleDotsIcon,
  CheckIcon, ClockCounterClockwiseIcon, DotsThreeIcon, EyeIcon, EyeSlashIcon, FileTextIcon, FireIcon, GearSixIcon,
  HeartIcon, HouseIcon, InfoIcon, LightningIcon, LinkSimpleIcon, ListNumbersIcon,
  LockKeyIcon, MagnifyingGlassIcon, MinusIcon, MonitorPlayIcon, MoonStarsIcon,
  PaperPlaneTiltIcon, PauseIcon, PictureInPictureIcon, PlayIcon, SignOutIcon,
  SkipForwardIcon, SparkleIcon, SpeakerHighIcon, SpeakerSlashIcon, SquareIcon,
  SquaresFourIcon, StarIcon, SunDimIcon, TrophyIcon, UserCircleIcon, XIcon,
  type Icon, type IconProps, type IconWeight,
} from "@phosphor-icons/react";

function glyph(Symbol: Icon, weight: IconWeight = "duotone") {
  return function Glyph(props: IconProps) {
    return <Symbol aria-hidden size={24} weight={weight} {...props} />;
  };
}

export const IHome = glyph(HouseIcon);
export const ISearch = glyph(MagnifyingGlassIcon);
export const IGrid = glyph(SquaresFourIcon);
export const IUser = glyph(UserCircleIcon);
export const IHeart = glyph(HeartIcon);
export const IHeartF = glyph(HeartIcon, "fill");
export const IStar = glyph(StarIcon);
export const IStarF = glyph(StarIcon, "fill");
export const ICommentF = glyph(ChatCircleDotsIcon, "fill");
export const IComment = glyph(ChatCircleDotsIcon);
export const IExpand = glyph(ArrowsOutIcon);
export const ICompress = glyph(ArrowsInIcon);
export const IBack = glyph(ArrowLeftIcon);
export const IChevR = glyph(CaretRightIcon);
export const IPlayF = glyph(PlayIcon, "fill");
export const IPauseF = glyph(PauseIcon, "fill");
export const ICheck = glyph(CheckIcon, "bold");
export const IClose = glyph(XIcon);
export const ITrophy = glyph(TrophyIcon);
export const IFireF = glyph(FireIcon);
export const IMore = glyph(DotsThreeIcon, "bold");
export const IEye = glyph(EyeIcon);
export const IEyeOff = glyph(EyeSlashIcon);
export const ILockF = glyph(LockKeyIcon);
export const IBoltF = glyph(LightningIcon);
export const IVol = glyph(SpeakerHighIcon);
export const IVolMute = glyph(SpeakerSlashIcon);
export const ISettings = glyph(GearSixIcon);
export const ILogout = glyph(SignOutIcon);
export const ILink = glyph(LinkSimpleIcon);
export const IClock = glyph(ClockCounterClockwiseIcon);
export const ISendF = glyph(PaperPlaneTiltIcon);
export const IRefresh = glyph(ArrowsClockwiseIcon);
export const ISparkF = glyph(SparkleIcon);
export const IMinus = glyph(MinusIcon);
export const ISquare = glyph(SquareIcon);
export const IPip = glyph(PictureInPictureIcon);
export const IFloat = glyph(ArrowSquareInIcon);
export const IChevronUp = glyph(CaretUpIcon);
export const IChevronDown = glyph(CaretDownIcon);
export const IRestore = glyph(BrowsersIcon);
export const ITheater = glyph(MonitorPlayIcon);
export const INext = glyph(SkipForwardIcon, "fill");
export const ISun = glyph(SunDimIcon);
export const IMoon = glyph(MoonStarsIcon);
export const IList = glyph(ListNumbersIcon);
export const IFileText = glyph(FileTextIcon);
export const IInfo = glyph(InfoIcon);
export const IBroom = glyph(BroomIcon);

export function Logo({ size = 28, className = "" }: { size?: number; className?: string }) {
  return <img width={size} height={size} className={className} src="/logo.png" alt="" draggable={false} />;
}
