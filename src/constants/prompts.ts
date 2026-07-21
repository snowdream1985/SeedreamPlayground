/**
 * 故事书/连环画提示词前缀模板 + 空态示例宫格数据。
 */
import type { AspectRatio, ModelId, SequentialMode, SizeTier } from "@/types/models";

/** 组图模式中文显示名 */
export const SEQUENTIAL_MODE_LABELS: Record<SequentialMode, string> = {
  off: "关闭",
  auto: "自动模式",
  storybook: "故事书",
  comic: "连环画",
};

/** 组图模式描述（下拉浮层用） */
export const SEQUENTIAL_MODE_DESC: Record<SequentialMode, string> = {
  off: "每次只生成一张图片",
  auto: "自动触发组图能力",
  storybook: "根据指定内容创建专属绘本",
  comic: "一句话生成动漫、连环画",
};

/**
 * 故事书前缀：引导模型按绘本形式输出组图。
 */
export const STORYBOOK_PREFIX =
  "请创作一本故事绘本：围绕以下主题，生成一组画面连贯、风格统一、按故事情节推进的绘本插图，每张图表现故事的一个关键场景。主题：";

/**
 * 连环画前缀：引导模型按连环画/动漫分镜形式输出组图。
 */
export const COMIC_PREFIX =
  "请创作一组连环画：围绕以下内容，生成一组情节连续、构图有分镜感、风格统一的连环画画面，每张图呈现故事的一个连续镜头。内容：";

/** 按组图模式拼接最终提示词 */
export function buildFinalPrompt(mode: SequentialMode, raw: string): string {
  const trimmed = raw.trim();
  switch (mode) {
    case "storybook":
      return STORYBOOK_PREFIX + trimmed;
    case "comic":
      return COMIC_PREFIX + trimmed;
    default:
      return trimmed;
  }
}

/** 空态示例宫格项 */
export interface ExampleItem {
  id: string;
  title: string;
  prompt: string;
  model: ModelId;
  sequentialMode: SequentialMode;
  sizeTier: SizeTier;
  aspectRatio: AspectRatio;
  maxImages: number;
  /** CSS 渐变占位（无需真实图片） */
  gradient: string;
}

export const EXAMPLES: ExampleItem[] = [
  {
    id: "ex-1",
    title: "国风山水",
    prompt: "水墨风格的千里江山图，层峦叠嶂，云雾缭绕，留白意境，东方美学",
    model: "doubao-seedream-5-0-pro",
    sequentialMode: "off",
    sizeTier: "2K",
    aspectRatio: "16:9",
    maxImages: 1,
    gradient: "linear-gradient(135deg, #667eea 0%, #764ba2 100%)",
  },
  {
    id: "ex-2",
    title: "森林绘本",
    prompt: "小狐狸在森林里寻找丢失的星星，遇到松鼠、猫头鹰和萤火虫，最后在山坡上看星星升起",
    model: "doubao-seedream-5-0-lite",
    sequentialMode: "storybook",
    sizeTier: "2K",
    aspectRatio: "3:4",
    maxImages: 4,
    gradient: "linear-gradient(135deg, #43e97b 0%, #38f9d7 100%)",
  },
  {
    id: "ex-3",
    title: "科幻都市",
    prompt: "未来赛博朋克城市夜景，霓虹灯光，雨后街道倒影，飞行汽车穿梭，电影感构图",
    model: "doubao-seedream-5-0-pro",
    sequentialMode: "off",
    sizeTier: "2K",
    aspectRatio: "21:9",
    maxImages: 1,
    gradient: "linear-gradient(135deg, #4facfe 0%, #00f2fe 100%)",
  },
  {
    id: "ex-4",
    title: "武侠连环画",
    prompt: "少年剑客竹林决战，从对峙、出剑到收剑的连续动作，水墨武侠风",
    model: "doubao-seedream-5-0-lite",
    sequentialMode: "comic",
    sizeTier: "3K",
    aspectRatio: "16:9",
    maxImages: 3,
    gradient: "linear-gradient(135deg, #fa709a 0%, #fee140 100%)",
  },
  {
    id: "ex-5",
    title: "治愈猫咪",
    prompt: "橘猫午后在窗台晒太阳，毛线球和绿植，柔和阳光，治愈系插画风格",
    model: "doubao-seedream-5-0-lite",
    sequentialMode: "off",
    sizeTier: "2K",
    aspectRatio: "1:1",
    maxImages: 1,
    gradient: "linear-gradient(135deg, #ffecd2 0%, #fcb69f 100%)",
  },
  {
    id: "ex-6",
    title: "太空漫游",
    prompt: "宇航员漂浮在粉色星云中，远处是巨大的行星与光环，梦幻配色，超现实主义",
    model: "doubao-seedream-5-0-pro",
    sequentialMode: "off",
    sizeTier: "1K",
    aspectRatio: "9:16",
    maxImages: 1,
    gradient: "linear-gradient(135deg, #a18cd1 0%, #fbc2eb 100%)",
  },
];

/** 提示词指南外链 */
export const PROMPT_GUIDE_URL = "https://www.volcengine.com/docs/82379/1829186";
/** 组图接入指南外链 */
export const SEQUENTIAL_GUIDE_URL =
  "https://www.volcengine.com/docs/82379/1824121#ec79cfda";
