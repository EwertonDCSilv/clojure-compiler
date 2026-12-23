;; Compiler-owned native `clojure.java.browse` namespace (#1229).
;;
;; Required namespaces and qualified references load this module offline.
;; `browse-url` opens a URL with the platform's opener script, run through
;; `clojure.java.shell/sh`: `/usr/bin/open` on macOS, otherwise the
;; `xdg-open` found by `which`. The script is resolved on first use and kept
;; in the `*open-url-script*` atom, which a caller may reset to choose another
;; program, as on the JVM.
;;
;; Differences from Clojure/JVM 1.12.5, all explicit:
;; - the opener runs to completion instead of being started in the
;;   background, and its output is discarded;
;; - there is no `java.awt.Desktop` or Swing fallback: without a script, or
;;   when the script cannot run, `browse-url` returns false.
(ns clojure.java.browse
  (:require [clojure.java.shell :as sh]
            [clojure.string :as str]))

(def ^:dynamic *open-url-script*
  "An atom holding the program `browse-url` runs with the URL, or
  `:uninitialized` until the first call resolves it."
  (atom :uninitialized))

(defn- macosx?
  "Whether the running system reports macOS as `os.name`."
  []
  (str/starts-with? (str/lower-case (str (System/getProperty "os.name"))) "mac os x"))

(defn- xdg-open-loc
  "The path of `xdg-open` reported by `which`, or nil when none is found."
  []
  (let [found (try (:out (sh/sh "which" "xdg-open"))
                   (catch Exception _ ""))]
    (when-not (str/blank? found)
      (str/trim-newline found))))

(defn- open-url-script-val
  "The opener script of the running platform, or nil when none is known."
  []
  (if (macosx?) "/usr/bin/open" (xdg-open-loc)))

(defn- resolved-script
  "The script in `*open-url-script*`, resolving and storing it on first use."
  []
  (let [script @*open-url-script*]
    (if (= :uninitialized script)
      (reset! *open-url-script* (open-url-script-val))
      script)))

(defn browse-url
  "Opens `url` (any value, converted with `str`) in the system browser and
  returns true, or false when no opener script is known or it cannot be run.
  Eager: waits for the script to exit, unlike the JVM, which only starts it."
  [url]
  (if-let [script (resolved-script)]
    (try
      (sh/sh script (str url))
      true
      (catch Exception _ false))
    false))
