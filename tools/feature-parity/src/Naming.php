<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\FeatureParity;

final class Naming
{
    public static function pascal(string $snake): string
    {
        return \str_replace('_', '', \ucwords($snake, '_'));
    }

    public static function snake(string $pascal): string
    {
        return \strtolower(\preg_replace('/(?<!^)[A-Z]/', '_$0', $pascal));
    }

    public static function typeTokens(string $protoName): array
    {
        $parts = \explode('.', $protoName);

        return \array_unique([\end($parts), \implode('_', $parts)]);
    }
}
