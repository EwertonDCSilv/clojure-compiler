(let [saved-in *in* saved-out *out* saved-err *err*
      saved-flush *flush-on-newline* saved-args *command-line-args*]
  (prn
    (with-out-str
      (with-in-str "first\nsecond\n"
        (binding [*err* *out* *flush-on-newline* false *command-line-args* ["outer"]]
          (try
            (binding [*flush-on-newline* true *command-line-args* ["inner"]]
              (prn (read-line) *flush-on-newline* *command-line-args*)
              (throw (ex-info "leave" {})))
            (catch Exception _
              (binding [*out* *err*] (prn (read-line) *flush-on-newline* *command-line-args*)))
            (finally (prn :finally *command-line-args*)))))))
  (prn (identical? saved-in *in*) (identical? saved-out *out*) (identical? saved-err *err*)
       (= saved-flush *flush-on-newline*) (= saved-args *command-line-args*)))
