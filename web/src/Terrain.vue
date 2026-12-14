<script setup lang="ts">
import type { Community } from "./scenario";
defineProps<{ points: number[][]; sites: Community[] }>();
// Hand-drawn fictional catchment. The seed keeps features in the same place between renders.
let seed = 304;
function random() {
  seed = (seed * 16807) % 2147483647;
  return seed / 2147483647;
}
const woods = Array.from({ length: 580 }, () => ({
  x: random() * 800,
  y: random() * 500,
  r: random() * 4 + 3,
}));
const towns = [
  [189, 146],
  [566, 101],
  [488, 369],
  [353, 259],
  [52, 353],
  [685, 248],
].flatMap(([cx, cy]) =>
  Array.from({ length: 46 }, () => {
    const x = cx + Math.round(random() * 10 - 5) * 11,
      y = cy + Math.round(random() * 7 - 3) * 10;
    return {
      x,
      y,
      w: random() * 5 + 3,
      h: random() * 4 + 3,
      angle: cx % 2 ? -25 : 21,
      cx,
      cy,
    };
  }),
);
</script>
<template>
  <svg
    class="terrain"
    viewBox="0 0 800 500"
    preserveAspectRatio="none"
    aria-hidden="true"
  >
    <defs>
      <path
        id="hills"
        d="M-10 185 Q33 210 81 157 T182 78 Q230 49 268 100 T346 97 Q381 30 472 47 L469 -10H-10Z M-20 260 Q58 212 94 245 T167 267 Q213 258 213 320 T304 358 Q381 345 398 443 L390 530H-20Z M653 0Q593 76 685 113 T699 200 L830 234V0Z"
      />
      <clipPath id="forest"><use href="#hills" /></clipPath>
      <path
        id="water"
        d="M800 143C683 206 778 286 627 295S584 430 470 433S425 477 307 510H820Z"
      />
      <path
        id="river"
        d="M196 -14C274 38 161 53 234 82S225 159 307 164 348 81 404 112 335 200 439 230 469 302 561 299Q609 300 664 342"
      />
      <path
        id="roads"
        d="M-20 95 C82 96 64 166 185 146S243 252 353 259 436 346 488 369 503 459 446 507 M354 259 Q378 157 491 144 T561 101 Q641 46 672 -9 M351 259 Q299 310 182 308 T40 364 L-15 427 M566 101 Q635 129 648 191 T750 252"
      />
      <path
        id="minor"
        d="M-8 198L117 127 157 56 208 65 280 25 390 42 420 172 355 266 237 400 8 437 M90 349 L157 237 180 149 294 64 360 70 420 17 M178 285 L267 207 324 215 432 172 522 219 534 309 455 415 257 347 100 484 M294 524 L322 394 450 366 501 279 586 229 596 165 442 96 562 -12 M500 268 L640 229 752 27 807 77 M80 133 L134 187 56 209 7 199"
      />
      <pattern
        id="plots"
        width="86"
        height="108"
        patternUnits="userSpaceOnUse"
        patternTransform="rotate(27)"
      >
        <path fill="#e1e6cb" d="M0 0h32v39H0zm35 18h48v19H35zM6 72h45v32H6z" />
        <path fill="#d6e2cc" d="M48 46h34v37H48zM35 0h30v13H35z" />
      </pattern>
      <pattern id="waves" width="34" height="16" patternUnits="userSpaceOnUse">
        <path
          d="M0 6q8 -3 16 0t18 0"
          stroke="#71bbc9"
          stroke-width=".8"
          fill="none"
        />
      </pattern>
    </defs>
    <path fill="#edf0df" d="M0 0h800v500H0z" />
    <path fill="url(#plots)" opacity=".46" d="M0 0h800v500H0z" />
    <use href="#hills" fill="#c3dfbd" />
    <g clip-path="url(#forest)" fill="#92c497" opacity=".38">
      <circle v-for="(p, i) in woods" :key="i" :cx="p.x" :cy="p.y" :r="p.r" />
      <use
        v-for="n in 11"
        :key="'h' + n"
        href="#hills"
        fill="none"
        stroke="#8cbb8b"
        stroke-width="1.3"
        :transform="'translate(' + -n * 13 + ' ' + -n * 5 + ')'"
      />
    </g>
    <use href="#minor" fill="none" stroke="#fff" stroke-width="3" />
    <g fill="#c8c8b9">
      <rect
        v-for="(t, i) in towns"
        :key="i"
        :x="t.x"
        :y="t.y"
        :width="t.w"
        :height="t.h"
        :transform="'rotate(' + t.angle + ' ' + t.cx + ' ' + t.cy + ')'"
      />
    </g>
    <use href="#river" fill="none" stroke="#89cad8" stroke-width="14" />
    <use href="#river" fill="none" stroke="#b4e0e7" stroke-width="11" />
    <use href="#roads" fill="none" stroke="#d3c7ae" stroke-width="10" />
    <use href="#roads" fill="none" stroke="#fffcf3" stroke-width="7" />
    <use href="#water" fill="#acdbe6" stroke="#87c9cf" stroke-width="3" />
    <use href="#water" fill="url(#waves)" opacity=".35" />
    <path
      v-for="([x, y], i) in points"
      :key="'route' + i"
      :d="
        'M353 259Q' +
        (176 + x * 4) +
        ' ' +
        (144 + y * 2.5) +
        ' ' +
        x * 8 +
        ' ' +
        y * 5
      "
      fill="none"
      :stroke="sites[i].accessible ? '#0c745f' : '#aa382b'"
      stroke-width="3"
      stroke-dasharray="6 6"
    />
  </svg>
</template>
