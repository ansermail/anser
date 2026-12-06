import React from "react";
import ReactDOM from "react-dom/client";
import { McpGuide } from "./mcp-guide";
import "../index.css";

document.body.classList.add("site-body");
ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <McpGuide />
  </React.StrictMode>,
);
