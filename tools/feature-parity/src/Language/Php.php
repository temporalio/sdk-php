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

final readonly class Php implements Language
{
    public function extensions(): array
    {
        return ['php'];
    }

    public function functionStart(): string
    {
        return '\bfunction\b';
    }

    public function methodToken(Rpc $rpc): string
    {
        return $rpc->method;
    }

    public function accessorTokens(Field $field): array
    {
        $pascal = Naming::pascal($field->name);

        return ["set$pascal", "get$pascal", "has$pascal", "clear$pascal"];
    }

    public function typeTokens(string $protoName): array
    {
        return Naming::typeTokens($protoName);
    }
}
