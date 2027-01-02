/**
 * The page of a public form, at `/f/…`: apart from the screens of the CRM, which visitors never
 * load. Its address is all it knows.
 */
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { PublicFormPage } from "./PublicFormPage.tsx";
import "./page.css";

const token = location.pathname.split("/")[2] ?? "";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <PublicFormPage token={token} />
  </StrictMode>,
);
