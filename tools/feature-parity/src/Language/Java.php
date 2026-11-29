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

final readonly class Java implements Language
{
    public function extensions(): array
    {
        return ['java', 'kt'];
    }

    public function functionStart(): string
    {
        return '^\s*(?:(?:public|protected|private|static|final|synchronized|abstract|default)\s+)+[\w<>\[\], ?.]+\s+\w+\s*\(|\bfun\s+\w+';
    }

    public function methodToken(Rpc $rpc): string
    {
        return \lcfirst($rpc->method);
    }

    public function accessorTokens(Field $field): array
    {
        $pascal = Naming::pascal($field->name);

        return [
            "set$pascal", "get$pascal", "has$pascal", "clear$pascal", "add$pascal", "addAll$pascal",
            "put$pascal", "putAll$pascal", "get{$pascal}List", "get{$pascal}Count", "get{$pascal}Map",
            "get{$pascal}OrBuilder", "get{$pascal}Value", "set{$pascal}Value",
        ];
    }

    public function typeTokens(string $protoName): array
    {
        return Naming::typeTokens($protoName);
    }
}
