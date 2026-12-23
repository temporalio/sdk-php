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
use Temporal\Internal\Workflow\Process\Awaiter;

/**
 * @psalm-type FunctionExecutor = \Closure(object|null, array): mixed
 * @internal
 */
class AutowiredPayloads extends Dispatcher
{
    private const DISPATCHER_FILE = __DIR__ . '/Dispatcher.php';

    /** @var \WeakMap<\Throwable, true>|null */
    private static ?\WeakMap $argumentErrors = null;

    private readonly ?\ReflectionType $variadicType;

    public function __construct(\ReflectionFunctionAbstract $fun)
    {
        parent::__construct($fun);
        $types = $this->getArgumentTypes();
        $this->variadicType = $fun->isVariadic() ? $types[\count($types) - 1] : null;
    }

    public static function isArgumentError(\Throwable $error): bool
    {
        return self::$argumentErrors !== null && isset(self::$argumentErrors[$error]);
    }

    public function dispatch(object $ctx, array $arguments): mixed
    {
        $suspensions = Awaiter::suspensionCount();

        try {
            return parent::dispatch($ctx, $arguments);
        } catch (\TypeError $e) {
            $bindingError = self::isBindingError($e);
            if (!$bindingError && Awaiter::keepsBodyError($suspensions)) {
                throw $e;
            }

            $error = new InvalidArgumentException($e->getMessage(), $e->getCode(), $e);
            if ($bindingError) {
                self::markArgumentError($error);
            }

            throw $error;
        }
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
            throw self::markArgumentError(new InvalidArgumentException($e->getMessage(), $e->getCode(), $e));
        }
        return $arguments;
    }

    private static function markArgumentError(InvalidArgumentException $error): InvalidArgumentException
    {
        if (self::$argumentErrors === null) {
            /** @var \WeakMap<\Throwable, true> $errors */
            $errors = new \WeakMap();
            self::$argumentErrors = $errors;
        }

        self::$argumentErrors[$error] = true;

        return $error;
    }

    private static function isBindingError(\TypeError $error): bool
    {
        $trace = $error->getTrace();
        $frame = $trace[0] ?? null;
        if (!isset($frame['function']) || ($frame['file'] ?? $trace[1]['file'] ?? null) !== self::DISPATCHER_FILE) {
            return false;
        }

        $function = isset($frame['class']) ? $frame['class'] . '::' . $frame['function'] : $frame['function'];
        $names = [$function, \explode("\0", $function, 2)[0]];
        if (isset($frame['class'])) {
            $names[] = \explode("\0", $frame['class'], 2)[0] . '::' . $frame['function'];
        }

        $message = $error->getMessage();

        foreach ($names as $name) {
            if (\str_starts_with($message, $name . '(): Argument #')
                || \str_starts_with($message, 'Too few arguments to function ' . $name . '(),')
            ) {
                return true;
            }
        }

        return false;
    }
}
