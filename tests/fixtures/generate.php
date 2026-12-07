<?php

/*
 * Generates php.json with the PHP package. To run it, install `tonysm/rich-text-laravel` and
 * `orchestra/testbench` somewhere else, and pass the path of the autoloader:
 *
 *     php tests/fixtures/generate.php /path/to/vendor/autoload.php > tests/fixtures/php.json
 *
 * It needs libxml2 before 2.14. With later versions, the PHP package drops Trix's attachments.
 */

namespace App\Models {
    require $argv[1];

    class User extends \Illuminate\Database\Eloquent\Model implements \Tonysm\RichTextLaravel\Attachables\AttachableContract
    {
        use \Tonysm\RichTextLaravel\Attachables\Attachable;

        public function richTextRender(array $options = []): string
        {
            return '<b>user</b>';
        }
    }
}

namespace {
    use App\Models\User;
    use Illuminate\Support\Facades\Crypt;
    use Illuminate\Support\Facades\Schema;
    use Tonysm\GlobalId\GlobalIdServiceProvider;
    use Tonysm\RichTextLaravel\Content;
    use Tonysm\RichTextLaravel\RichTextLaravelServiceProvider;

    $app = \Orchestra\Testbench\Foundation\Application::create();
    $app['config']->set('app.key', 'base64:'.base64_encode(str_repeat('k', 32)));
    $app['config']->set('app.name', 'Laravel');
    $app->register(GlobalIdServiceProvider::class);
    $app->register(RichTextLaravelServiceProvider::class);

    Schema::create('users', function ($table) {
        $table->id();
        $table->timestamps();
    });
    $user = User::create();
    $sgid = $user->richTextSgid();

    $figure = fn (array $attachment, array $attributes = []) => sprintf(
        '<figure data-trix-attachment="%s" data-trix-attributes="%s"></figure>',
        e(json_encode($attachment)),
        e(json_encode((object) $attributes)),
    );
    $attachment = fn (array $attributes) => sprintf(
        '<rich-text-attachment %s></rich-text-attachment>',
        collect($attributes)->map(fn ($value, $key) => $key.'="'.e($value).'"')->implode(' '),
    );
    $image = ['contentType' => 'image/png', 'url' => 'https://example.com/a.png', 'width' => 20, 'height' => 10, 'filename' => 'a.png', 'filesize' => 2048];

    $trix = '<h1>Hi &amp; bye</h1><div>Hello '.$figure(['sgid' => $sgid, 'contentType' => 'application/octet-stream', 'content' => '<b>old</b>']).'!</div>'
        .$figure($image, ['caption' => 'A "cat"']);
    $lexxy = '<h2>Hi</h2><p>Hello '.$attachment(['sgid' => $sgid, 'content-type' => 'application/octet-stream', 'content' => json_encode('<b>old</b>')]).'!</p>'
        .$attachment(['content-type' => 'image/png', 'url' => 'https://example.com/a.png', 'caption' => 'A "cat"']);

    echo json_encode([
        'key' => config('app.key'),
        'sgid' => $sgid,
        'trix' => Content::toStorage($trix),
        'lexxy' => Content::toStorage($lexxy),
        'encrypted' => Crypt::encryptString('<p>secret</p>'),
    ], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES), "\n";
}
