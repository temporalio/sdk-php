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

final readonly class TypeScript implements Language
{
    public function extensions(): array
    {
        return ['ts'];
    }

    public function functionStart(): string
    {
        return '\bfunction\b|^\s*(?:(?:public|private|protected|static|async)\s+)+[\w$]+\s*[<(]|^\s*(?:export\s+)?const\s+[\w$]+\s*=\s*(?:async\s*)?\(';
    }

    public function methodToken(Rpc $rpc): string
    {
        return \lcfirst($rpc->method);
    }

    public function accessorTokens(Field $field): array
    {
        return [$field->jsonName];
    }

    public function typeTokens(string $protoName): array
    {
        $parts = \explode('.', $protoName);

        return \array_unique([...Naming::typeTokens($protoName), 'I' . \end($parts)]);
    }
}
