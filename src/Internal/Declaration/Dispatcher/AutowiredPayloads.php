<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Internal\Declaration\Dispatcher;

use Temporal\DataConverter\ValuesInterface;
use Temporal\Exception\InvalidArgumentException;
use Temporal\Internal\Support\Reflection;

/**
 * @psalm-type FunctionExecutor = \Closure(object|null, array): mixed
 * @internal
 */
class AutowiredPayloads extends Dispatcher
{
    private readonly ?\ReflectionType $variadicType;

    public function __construct(
        private readonly \ReflectionFunctionAbstract $function,
    ) {
        parent::__construct($function);
        $types = $this->getArgumentTypes();
        $this->variadicType = $function->isVariadic() ? $types[\count($types) - 1] : null;
    }

    public function resolveArguments(ValuesInterface $values): array
    {
        $arguments = [];
        try {
            $types = $this->getArgumentTypes();
            $declared = \count($types);
            for ($i = 0, $count = $values->count(); $i < $count; $i++) {
                $arguments[] = $values->getValue($i, $i < $declared ? $types[$i] : $this->variadicType);
            }
        } catch (\Throwable $e) {
            throw new InvalidArgumentException($e->getMessage(), $e->getCode(), $e);
        }

        Reflection::assertArguments($this->function, $arguments);

        return $arguments;
    }
}
