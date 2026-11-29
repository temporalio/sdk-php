<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\FeatureParity\Language;

use Temporal\FeatureParity\Naming;
use Temporal\FeatureParity\Spec\Field;
use Temporal\FeatureParity\Spec\Rpc;

final readonly class Python implements Language
{
    public function extensions(): array
    {
        return ['py'];
    }

    public function functionStart(): string
    {
        return '^\s*(?:async\s+)?def\s';
    }

    public function methodToken(Rpc $rpc): string
    {
        return Naming::snake($rpc->method);
    }

    public function accessorTokens(Field $field): array
    {
        return [$field->name];
    }

    public function typeTokens(string $protoName): array
    {
        return Naming::typeTokens($protoName);
    }
}
