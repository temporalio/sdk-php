<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\FeatureParity\Spec;

enum ItemKind: string
{
    case Rpc = 'rpc';
    case Field = 'field';
    case Enum = 'enum';
}
