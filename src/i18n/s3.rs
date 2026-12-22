//! Texts of the interface in both languages: the S3 extension.

use super::Lang;

pub(super) fn t(key: &str, lang: Lang) -> Option<&'static str> {
    Some(match (key, lang) {
        ("ext_s3_desc", Lang::En) => "The project kept in a bucket: Amazon S3, MinIO, R2… (beta)",
        ("ext_s3_desc", Lang::Fr) => "Le projet gardé dans un bucket : Amazon S3, MinIO, R2… (bêta)",
        ("s3_hint", Lang::En) => "In beta: keep a copy elsewhere (git, a backup) for now. The project's files are synced both ways with the bucket: when the project opens, on each save or change of a file, and every so many minutes for the changes made elsewhere; its shortcut ({key}) syncs at once. A page changed on both sides keeps your text, the other one is written next to it as \"Page (S3 date)\". The keys are written in settings.yaml.",
        ("s3_hint", Lang::Fr) => "En bêta : gardez une autre copie (git, une sauvegarde) pour l'instant. Les fichiers du projet sont synchronisés dans les deux sens avec le bucket : à l'ouverture du projet, à chaque enregistrement ou changement d'un fichier, et toutes les N minutes pour les changements faits ailleurs ; son raccourci ({key}) synchronise tout de suite. Une page modifiée des deux côtés garde votre texte, l'autre est écrite à côté sous le nom « Page (S3 date) ». Les clés sont écrites dans settings.yaml.",
        ("s3_endpoint", Lang::En) => "Address of the service (empty: Amazon S3)",
        ("s3_endpoint", Lang::Fr) => "Adresse du service (vide : Amazon S3)",
        ("s3_region", Lang::En) => "Region",
        ("s3_region", Lang::Fr) => "Région",
        ("s3_bucket", Lang::En) => "Bucket",
        ("s3_bucket", Lang::Fr) => "Bucket",
        ("s3_prefix", Lang::En) => "Folder in the bucket (empty: the project's folder name)",
        ("s3_prefix", Lang::Fr) => "Dossier dans le bucket (vide : le nom du dossier du projet)",
        ("s3_access_key", Lang::En) => "Access key",
        ("s3_access_key", Lang::Fr) => "Clé d'accès",
        ("s3_secret_key", Lang::En) => "Secret key",
        ("s3_secret_key", Lang::Fr) => "Clé secrète",
        ("s3_sync_minutes", Lang::En) => "Also sync every (minutes)",
        ("s3_sync_minutes", Lang::Fr) => "Synchroniser aussi toutes les (minutes)",
        ("s3_sync_minutes_hint", Lang::En) => "For the changes made on other computers. 0: only when the project opens and on the changes here.",
        ("s3_sync_minutes_hint", Lang::Fr) => "Pour les changements faits sur d'autres ordinateurs. 0 : seulement à l'ouverture du projet et sur les changements faits ici.",
        ("s3_failed", Lang::En) => "S3 sync failed:",
        ("s3_failed", Lang::Fr) => "Synchronisation S3 échouée :",
        ("s3_conflicts", Lang::En) => "S3: changed on both sides, the other version kept as",
        ("s3_conflicts", Lang::Fr) => "S3 : modifié des deux côtés, l'autre version gardée sous",
        ("s3_synced", Lang::En) => "S3: synced",
        ("s3_synced", Lang::Fr) => "S3 : synchronisé",
        ("s3_off", Lang::En) => "The S3 extension is off or not set up (Settings › Extensions)",
        ("s3_off", Lang::Fr) => "L'extension S3 est désactivée ou pas configurée (Paramètres › Extensions)",
        ("shortcut_s3_sync", Lang::En) => "S3: sync now",
        ("shortcut_s3_sync", Lang::Fr) => "S3 : synchroniser maintenant",
        _ => return None,
    })
}
