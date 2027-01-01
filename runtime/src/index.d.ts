// Without one of these in the game there's nothing to find, and nothing that needs it.
// @ts-ignore
import type React from "@rbxts/react";
// @ts-ignore
import type Vide from "@rbxts/vide";

/** `a b c d e f`, as in an SVG: `x' = a x + c y + e` and `y' = b x + d y + f`. */
export type Transform = readonly [a: number, b: number, c: number, d: number, e: number, f: number];

/** `currentColor` is the colour that's given when the drawing is shown. */
export type Color = Color3 | "currentColor";

export interface Stop {
	/** From 0, where the gradient begins, to 1, where it ends. */
	readonly offset: number;
	readonly stopColor: Color;
	readonly stopOpacity?: number;
}

/** Whether colours are mixed by their numbers, or as light. */
export type Interpolation = "sRGB" | "linearRGB";

interface BaseGradient {
	readonly stops: ReadonlyArray<Stop>;
	/** How it goes on past its ends: with the colour there, which is the default, back again, or from the start. */
	readonly spreadMethod?: "pad" | "reflect" | "repeat";
	readonly colorInterpolation?: Interpolation;
	readonly gradientTransform?: Transform;
}

export interface LinearGradient extends BaseGradient {
	readonly type: "linear";
	readonly x1: number;
	readonly y1: number;
	readonly x2: number;
	readonly y2: number;
}

export interface RadialGradient extends BaseGradient {
	readonly type: "radial";
	readonly cx: number;
	readonly cy: number;
	readonly r: number;
	/** Where it begins, which is its middle unless these say otherwise. */
	readonly fx?: number;
	readonly fy?: number;
	/** The radius it begins at. */
	readonly fr?: number;
}

export type Paint = Color | LinearGradient | RadialGradient;

export interface Shape<Id extends string = string> {
	/** Every command that an SVG's path has, absolute or relative. */
	readonly d: string;
	/** Without one the inside stays empty, unlike in an SVG, where it is black. */
	readonly fill?: Paint;
	readonly fillRule?: "nonzero" | "evenodd";
	readonly stroke?: Paint;
	/** 1 unless it says otherwise, as are the rest of an SVG's defaults. */
	readonly strokeWidth?: number;
	readonly strokeLinecap?: "butt" | "round" | "square";
	readonly strokeLinejoin?: "miter" | "round" | "bevel";
	readonly strokeMiterlimit?: number;
	readonly strokeDasharray?: ReadonlyArray<number>;
	readonly strokeDashoffset?: number;
	readonly opacity?: number;
	/** With `crispEdges` and `optimizeSpeed` it has hard edges: a pixel is in it or it isn't. */
	readonly shapeRendering?: "auto" | "optimizeSpeed" | "crispEdges" | "geometricPrecision";
	readonly transform?: Transform;
	/** What `colors` calls it. */
	readonly id?: Id;
}

/** As much across as down, or something else for each. */
export type Size = number | Vector2;

/** A shadow of the shapes in a group, cast by how opaque they are. */
export interface Shadow {
	readonly color: Color;
	readonly opacity?: number;
	/** How far it lies from the shapes. */
	readonly x?: number;
	readonly y?: number;
	/** How much further it goes than the shapes on each side, or less far when it's below 0. */
	readonly spread?: Size;
	/** How blurred it is: the `stdDeviation` of an SVG, which is half of what a design tool calls a blur. */
	readonly blur?: Size;
	/** It falls inside the shapes, over them, and not behind them. */
	readonly inset?: boolean;
	/** Shapes that are partly see-through cast the shadow of opaque ones. */
	readonly solid?: boolean;
	/** It doesn't show through the shapes. */
	readonly knockout?: boolean;
}

/** Shapes that are drawn together first, and then laid over the rest as one. */
export interface Group<Id extends string = string> {
	readonly shapes: ReadonlyArray<Node<Id>>;
	/** Those behind the shapes lie over one another in this order, and so do those inside. */
	readonly shadows?: ReadonlyArray<Shadow>;
	/** Only the shadows show, and not the shapes. */
	readonly shadowOnly?: boolean;
	/** Makes all of it thicker on each side, the shadows too, or thinner when it's below 0. */
	readonly spread?: Size;
	/** Blurs all of it, the shadows too: the `stdDeviation` of an SVG. */
	readonly blur?: Size;
	/**
	 * How its shadows, its blur and the groups in it are mixed. The shapes in it always mix in sRGB, and so does all of it
	 * without this, where an SVG takes `linearRGB`.
	 */
	readonly colorInterpolationFilters?: Interpolation;
	readonly opacity?: number;
	/** The group shows only where these are. */
	readonly mask?: ReadonlyArray<Node>;
	/** Whether it goes by how opaque the mask is, which is the default, or by how bright as well, in sRGB or in linear RGB. */
	readonly maskType?: "alpha" | "luminance" | "linearLuminance";
	readonly transform?: Transform;
}

export type Node<Id extends string = string> = Shape<Id> | Group<Id>;

/** A picture in shapes. What lies outside `0 0 width height` is cut off. `Id` is what its shapes are called. */
export interface Drawing<Id extends string = string> {
	readonly width: number;
	readonly height: number;
	readonly shapes: ReadonlyArray<Node<Id>>;
}

export interface Outline {
	readonly color: Color3;
	/** How far it goes past the edge, in the drawing's own units. */
	readonly width: number;
}

export interface Look<Id extends string = string> {
	/** What `currentColor` is. White unless this says otherwise. */
	readonly color?: Color3 | undefined;
	/** Other colours for the shapes with these ids. */
	readonly colors?: { readonly [id in Id]?: Color3 } | undefined;
	/** Another width for every line, in the drawing's own units. */
	readonly strokeWidth?: number | undefined;
	/** A line round the whole of it. The picture gets room for it on every side. */
	readonly outline?: Outline | undefined;
	/**
	 * The part that stretches when the label has another shape, in the drawing's own units, as `SliceCenter` is of an image.
	 * What's outside it keeps its shape, such as the corners of a panel. One unit is one pixel in the layout, unless a `size`
	 * is given for the whole drawing.
	 */
	readonly slice?: Rect | undefined;
}

export interface Shown {
	/** Shows another drawing, or the same with another look. */
	set<Id extends string>(this: Shown, drawing: Drawing<Id>, look?: Look<NoInfer<Id>>, size?: number): void;
	/** Gives back its room, and leaves the label empty. Destroying the label does this too. */
	destroy(this: Shown): void;
}

/**
 * Shows a drawing in a label or a button, and keeps it sharp when that changes its size. It takes the place of what was
 * shown there before, which stays until this one is ready.
 *
 * With a `size`, which is how many pixels long the picture is in the layout, it doesn't go by the size of the label. That's
 * for a label that something scales, as it would be drawn again and again while it grows.
 */
export function show<Id extends string>(
	label: ImageLabel | ImageButton,
	drawing: Drawing<Id>,
	look?: Look<NoInfer<Id>>,
	size?: number,
): Shown;

/**
 * Draws pictures before they're needed, such as while the game loads, and waits until they're there. Give it some drawings
 * or a whole module of them, with the size and the look that they'll be shown with. After ten seconds it goes on without
 * what isn't there yet, and that still comes.
 */
export function prepareAsync(
	drawings: ReadonlyArray<Drawing> | { readonly [name: string]: Drawing },
	size: number,
	look?: Look,
): void;

interface OwnProps<Id extends string> extends Look<NoInfer<Id>> {
	readonly drawing: Drawing<Id>;
	/**
	 * How many pixels long the picture is in the layout. Without one it's as large as the drawing says, unless it gets a
	 * `Size`, as a panel with a `slice` does.
	 */
	readonly size?: number | undefined;
}

/** What `show` sets by itself. */
type Shows = "Image" | "ImageColor3" | "ImageContent" | "ScaleType" | "SliceCenter" | "SliceScale";

export type ReactSvgProps<Id extends string = string> = OwnProps<Id> &
	Omit<React.InstanceProps<ImageLabel>, "ref" | Shows>;

/**
 * A React component that shows a drawing in an ImageLabel, made with the React of the game. It takes the `drawing`, its
 * `size` and what a look has, and hands everything else on to the label.
 */
export function reactComponent(
	react: Pick<typeof React, "createElement" | "useLayoutEffect" | "useRef">,
): <Id extends string>(this: void, props: ReactSvgProps<Id>) => React.ReactElement;

export type VideSvgProps<Id extends string = string> = {
	readonly [K in keyof OwnProps<Id>]: OwnProps<Id>[K] | (() => OwnProps<Id>[K]);
} & Omit<Vide.InstanceAttributes<ImageLabel>, Shows>;

/** The same for Vide. Each of its properties can be a source, and the picture then follows that. */
export function videComponent(
	vide: Pick<typeof Vide, "cleanup" | "create" | "effect" | "read">,
): <Id extends string>(this: void, props: VideSvgProps<Id>) => ImageLabel;

/**
 * The pixels of a drawing, for an EditableImage of your own, such as on a part. Four bytes for each: red, green, blue and
 * alpha, as `WritePixelsBuffer` takes them.
 */
export function pixels<Id extends string>(drawing: Drawing<Id>, size: Vector2, look?: Look<NoInfer<Id>>): buffer;

/** Paths for what's awkward to write by hand. */
export const paths: {
	circle(this: void, x: number, y: number, radius: number): string;
	rect(this: void, x: number, y: number, width: number, height: number, radius?: number): string;
	/** Part of a circle, clockwise from one angle to another. They're degrees, and 0 is at the top. */
	arc(this: void, x: number, y: number, radius: number, from: number, to: number): string;
	/** A slice of a circle, with the same angles as an arc. */
	pie(this: void, x: number, y: number, radius: number, from: number, to: number): string;
};

export const settings: {
	/**
	 * Pixels drawn for each pixel that Roblox lays things out by. The screen of a phone has two or three, and Roblox doesn't
	 * say how many.
	 */
	density: number;
	/**
	 * Milliseconds that drawing may take of a frame. What doesn't fit comes a few frames later. With `math.huge` everything
	 * is drawn at once, however long the game stands still for it.
	 */
	budget: number;
	/** How many Actors help when there's more to draw than fits in a frame. Each has the same `budget`. 0 for none. */
	workers: number;
};
