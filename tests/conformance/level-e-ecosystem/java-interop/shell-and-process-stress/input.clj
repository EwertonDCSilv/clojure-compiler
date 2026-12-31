(ns e.java-interop.shell-and-process-stress
  (:require [clojure.java.shell :as shell]
            [clojure.string :as str]))

(defn show [x & xs]
  (println (reduce (fn [acc y] (str acc " " (pr-str y))) (pr-str x) xs)))

(show (shell/sh "echo" "hello" "world"))
(show (shell/sh "cat" :in "line 1\nlinha 2 ✓\n"))
(show (:out (shell/sh "pwd" :dir "/")))
(show (:out (shell/sh "sh" "-c" "echo \"$CLJN_X-$CLJN_Y\"" :env {"CLJN_X" "1" "CLJN_Y" "dois"})))
(show (:out (shell/sh "sh" "-c" "echo \"[$HOME]\"" :env {"CLJN_X" "1"})))
(show (shell/sh "sh" "-c" "echo out; echo err 1>&2; exit 3"))
(show (:exit (shell/sh "true")) (:exit (shell/sh "false")))
(show (count (:out (shell/sh "head" "-c" "2000" "/dev/zero"))))
(show (count (:out (shell/sh "cat" :in (apply str (repeat 1000 "ab"))))))
(show (try (shell/sh "cljn-no-such-command")
           (catch java.io.IOException e (.getMessage e))))
(let [pid (.pid (java.lang.ProcessHandle/current))]
  (show (pos? pid) (= (str pid) (str/trim (:out (shell/sh "sh" "-c" "echo $PPID")))))
  (show (= pid (.pid (java.lang.ProcessHandle/current)))))
(show (System/getProperty "os.name") (System/getProperty "line.separator"))
(show (contains? #{"amd64" "aarch64"} (System/getProperty "os.arch")))
(show (string? (System/getProperty "java.version"))
      (<= 21 (Integer/parseInt (first (str/split (System/getProperty "java.version") #"\.")))))
