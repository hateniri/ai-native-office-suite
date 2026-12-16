/* A chooser substitute for the Linux E2E process. The shipped executable and
 * the PDF creation, naming and atomic write paths run exactly as installed. */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <gtk/gtk.h>
#include <stdio.h>

static const char *chosen(GtkFileChooser *chooser) {
    const char *control = g_getenv("JK_TEST_PDF_CHOICE");
    if (!control || !GTK_IS_FILE_CHOOSER(chooser) ||
        gtk_file_chooser_get_action(chooser) != GTK_FILE_CHOOSER_ACTION_SAVE)
        return NULL;
    return g_file_test(control, G_FILE_TEST_IS_REGULAR) ? control : NULL;
}

static gboolean accept_choice(gpointer data) {
    GtkNativeDialog *dialog = GTK_NATIVE_DIALOG(data);
    g_signal_emit_by_name(dialog, "response", GTK_RESPONSE_ACCEPT);
    g_object_unref(dialog);
    return G_SOURCE_REMOVE;
}

void gtk_native_dialog_show(GtkNativeDialog *dialog) {
    const char *control = chosen((GtkFileChooser *)dialog);
    if (control) {
        gchar *name = gtk_file_chooser_get_current_name(GTK_FILE_CHOOSER(dialog));
        gchar *receipt = g_strconcat(control, ".suggested", NULL);
        g_file_set_contents(receipt, name, -1, NULL);
        g_free(name);
        g_free(receipt);
        g_idle_add(accept_choice, g_object_ref(dialog));
        return;
    }
    void (*real_show)(GtkNativeDialog *) = dlsym(RTLD_NEXT,"gtk_native_dialog_show");
    real_show(dialog);
}

gchar *gtk_file_chooser_get_filename(GtkFileChooser *chooser) {
    const char *control = chosen(chooser);
    if (control) {
        gchar *value = NULL;
        if (g_file_get_contents(control, &value, NULL, NULL))
            return value;
    }
    gchar *(*real_name)(GtkFileChooser *) = dlsym(RTLD_NEXT,"gtk_file_chooser_get_filename");
    return real_name(chooser);
}
