import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [react()],
  server: {
    port: 5173,
    proxy: {
      "/api": "http://127.0.0.1:3000",
      "^/attachments/(download|preview|thumbnail)/": "http://127.0.0.1:3000",
      "^/contacts/[^/]+/photo(?:[?]|$)": "http://127.0.0.1:3000",
      "^/conversations/[^/]+/(photo|export)(?:[?]|$)": "http://127.0.0.1:3000"
    }
  }
});
