(ns e.java-interop.string-replace-members)

(defn- double-escape [^String x]
  (.replace (.replace x "\\" "\\\\") "$" "\\$"))

(defn- header? [header-name entry]
  (.equalsIgnoreCase header-name (key entry)))

(defn -main []
  (println (double-escape "a\\b$c"))
  (prn [(.replace "a.b.c" "." "/") (.replace "a-b-c" \- \+) (.replace "ab" "" "-")
        (.replace "//x//" "//" "/") (.replace "abc" "z" "y")])
  (prn [(.replaceAll "/root/a" "^/" "") (.replaceAll "a1b22" "(\\d+)" "<$1>")
        (.replaceAll "x.y" "\\." "\\$") (.replaceAll "aaa" "a*" "-")])
  (prn [(.toLowerCase "Content-TYPE") (.toUpperCase "gzip, Br")])
  (prn (filter #(header? "content-length" %) {"Content-Length" "3" "Host" "h"}))
  (prn [(.equalsIgnoreCase "abc" "ABC") (.equalsIgnoreCase "abc" "abd")
        (.equalsIgnoreCase "abc" nil)])
  (prn [(Long/valueOf "42") (Long/valueOf "-7")]))

(-main)
