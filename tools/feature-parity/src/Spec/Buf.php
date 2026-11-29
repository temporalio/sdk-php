<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\FeatureParity\Spec;

use Temporal\FeatureParity\Shell;

final class Buf
{
    public static function image(string $dir): array
    {
        $json = Shell::run('buf build ' . \escapeshellarg($dir) . ' --exclude-source-info -o -#format=json');

        return \json_decode($json, true, flags: \JSON_THROW_ON_ERROR);
    }
}
