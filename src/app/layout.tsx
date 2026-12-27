import { Geist, Geist_Mono } from "next/font/google";
import "./globals.css";
import { NavContextProvider } from "@/contexts/NavContext";
import { Navbar } from "@/components/Navbar";

const geistSans = Geist({
  variable: "--font-geist-sans",
  subsets: ["latin"],
});

const geistMono = Geist_Mono({
  variable: "--font-geist-mono",
  subsets: ["latin"],
});

export default function RootLayout({ children }: LayoutProps<"/">) {
  return (
    <html
      lang="en"
      className={`${geistSans.variable} ${geistMono.variable} h-full antialiased`}
    >
      <NavContextProvider>
        <body className="flex h-full bg-base-100 text-base-content">
          <Navbar />
          <main className="flex-1">{children}</main>
        </body>
      </NavContextProvider>
    </html>
  );
}
