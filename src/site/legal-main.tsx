import React from "react";
import ReactDOM from "react-dom/client";
import { LegalPage } from "./legal";
import "../index.css";

document.body.classList.add("site-body");
const kind = document.body.dataset.legal === "terms" ? "terms" : "privacy";
ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <LegalPage kind={kind} />
  </React.StrictMode>,
);
