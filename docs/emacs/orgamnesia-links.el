;;; orgamnesia-links.el --- Orgamnesia's blocks of links, updated from Emacs  -*- lexical-binding: t; -*-

;; Orgamnesia writes blocks of links as org-mode dynamic blocks:
;;
;;   #+BEGIN: links                              the pages pointing to this one
;;   #+END:
;;   #+BEGIN: links :tags "open-source+software" the pages (else headlines) a tag search finds
;;   #+END:
;;
;; With this file loaded, Emacs fills them too: C-c C-x C-u on a block
;; (`org-dblock-update'), or C-u C-c C-x C-u for every block of the page.
;;
;; The project: the folder holding `pages/' above the page, else the page's folder;
;; its .org files, but those of `templates/' and of hidden folders.

;;; Code:

(require 'org)
(require 'cl-lib)

(defun orgamnesia--root (file)
  "The folder of the pages of the project FILE is in."
  (let ((top (locate-dominating-file file "pages")))
    (if top (expand-file-name "pages" top) (file-name-directory file))))

(defun orgamnesia--name (page file)
  "The name links give PAGE, as Orgamnesia does: its path from the pages folder
of FILE's project, without extension (Tools/Office)."
  (let ((root (orgamnesia--root file)))
    (file-name-sans-extension
     (if (file-in-directory-p page root) (file-relative-name page root) (file-name-nondirectory page)))))

(defun orgamnesia--pages (file)
  "The org pages of the project of FILE, but FILE itself, sorted by name."
  (let* ((root (orgamnesia--root file))
         (project (file-name-directory (directory-file-name root)))
         (journals (expand-file-name "journals" project))
         (dirs (list root))
         pages)
    (when (file-directory-p journals) (push journals dirs))
    (dolist (dir dirs)
      (dolist (f (directory-files-recursively
                  dir "\\.org\\'" nil
                  (lambda (d) (not (or (string-prefix-p "." (file-name-nondirectory d))
                                       (equal (file-name-nondirectory d) "templates"))))))
        ;; Not Emacs' lock files (`.#page.org'), nor the page itself
        (unless (or (string-match-p "\\`[.#]" (file-name-nondirectory f)) (file-equal-p f file))
          (push f pages))))
    (sort pages (lambda (a b) (string< (orgamnesia--name a file) (orgamnesia--name b file))))))

(defun orgamnesia--backlinks (file)
  "Names of the pages linking to FILE: a [[link]] to it, or its name as a tag."
  (let* ((name (regexp-quote (file-name-base file)))
         (link (concat "\\[\\[\\(?:[^]\n]*/\\)?" name "\\(?:]\\|::\\|#\\||\\|\\.org]\\)"))
         (tag (concat "\\(?:^\\|[^[:alnum:]_]\\)[#:]" name "\\(?:[^[:alnum:]_@#%-]\\|$\\)"))
         (case-fold-search t)
         names)
    (dolist (f (orgamnesia--pages file))
      (with-temp-buffer
        (insert-file-contents f)
        (when (or (progn (goto-char (point-min)) (re-search-forward link nil t))
                  (progn (goto-char (point-min)) (re-search-forward tag nil t)))
          (push (orgamnesia--name f file) names))))
    (sort (delete-dups names) #'string<)))

(defun orgamnesia--org-match (match)
  "MATCH as org-mode reads it.
A tag with a dash inside (open-source), which Orgamnesia reads as one tag,
is written {^open-source$}: for org-mode, a dash excludes."
  (replace-regexp-in-string
   "[[:alnum:]_@#%][-[:alnum:]_@#%]*"
   (lambda (tag) (if (string-search "-" tag) (concat "{^" (regexp-quote tag) "$}") tag))
   match t t))

(defun orgamnesia--tag-links (match file)
  "What the tag search MATCH (a+b-c|d, as in Orgamnesia) finds in the project of
FILE: a page whose file tags match, else its matching headlines (not their
sub-headlines)."
  (let* ((match (orgamnesia--org-match match))
         (matcher (cdr (org-make-tags-matcher match)))
         links)
    (dolist (f (orgamnesia--pages file))
      (with-temp-buffer
        (insert-file-contents f)
        (let ((org-inhibit-startup t)) (org-mode))
        (let ((name (orgamnesia--name f file)))
          (if (funcall matcher nil org-file-tags 0)
              (push name links)
            (org-map-entries
             (lambda ()
               (push (concat name "::*" (org-get-heading t t t t)) links)
               ;; Its sub-headlines inherit the tags: the headline is enough
               (setq org-map-continue-from (save-excursion (org-end-of-subtree t t))))
             match)))))
    (nreverse links)))

(defun org-dblock-write:links (params)
  "Fill an Orgamnesia block of links (see the top of this file)."
  (let* ((tags (plist-get params :tags))
         (file (buffer-file-name))
         (links (if tags
                    (orgamnesia--tag-links (format "%s" tags) file)
                  (orgamnesia--backlinks file))))
    (insert (mapconcat (lambda (l) (concat "- [[" l "]]")) links "\n"))))

(provide 'orgamnesia-links)
;;; orgamnesia-links.el ends here
