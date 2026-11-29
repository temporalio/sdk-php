<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\FeatureParity\Language;

use Temporal\FeatureParity\Spec\Field;
use Temporal\FeatureParity\Spec\Rpc;

interface Language
{
    public function extensions(): array;

    public function functionStart(): string;

    public function methodToken(Rpc $rpc): string;

    public function accessorTokens(Field $field): array;

    public function typeTokens(string $protoName): array;
}
