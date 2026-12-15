import {createElement} from "react";
import {renderToStaticMarkup} from "react-dom/server";
import {Resvg} from "@resvg/resvg-js";
import {PanelRight, EyeOff, MousePointer2, ScanEye, Crosshair, Shield, Users, NotebookPen, ChevronsUp, ArrowDownUp} from "lucide-react";
import {writeFileSync} from "node:fs";

const icons = [PanelRight, EyeOff, MousePointer2, ScanEye, Crosshair, Shield, Users, NotebookPen, ChevronsUp, ArrowDownUp];
const masks = icons.map(icon => {
  const svg = renderToStaticMarkup(createElement(icon, {size:48,strokeWidth:1.75}));
  return new Resvg(svg).render().pixels.filter((_,i)=>i%4===3);
});
writeFileSync("lucide.alpha",Buffer.concat(masks));
