<?php

declare(strict_types=1);

namespace Temporal\Internal\Support;

use Temporal\Exception\InvalidArgumentException;

/**
 * @internal
 */
final class Reflection
{
    /**
     * Sorts the given arguments according to the order of the method's parameters.
     * If the method has default values, they will be used for missing arguments.
     * If the method has no default values, an exception will be thrown.
     *
     * @template T
     *
     * @param array<int|string, T> $args
     * @return list<T> Unnamed list of arguments in the correct order.
     */
    public static function orderArguments(\ReflectionFunctionAbstract $method, array $args): array
    {
        if ($args === [] || \array_is_list($args)) {
            return $args;
        }

        if (\count($args) > $method->getNumberOfParameters()) {
            throw new InvalidArgumentException(\sprintf(
                'Too many arguments passed to %s: defined %d, got %d.',
                self::methodName($method),
                $method->getNumberOfParameters(),
                \count($args),
            ));
        }

        $finalArgs = [];

        foreach ($method->getParameters() as $i => $parameter) {
            $name = $parameter->getName();

            $isPositional = \array_key_exists($i, $args);
            $isNamed = \array_key_exists($name, $args);

            if ($isPositional && $isNamed) {
                throw new InvalidArgumentException(\sprintf(
                    'Parameter #%d $%s of %s received two conflicting arguments - named and positional.',
                    $i,
                    $name,
                    self::methodName($method),
                ));
            }

            $finalArgs[] = match (true) {
                $isPositional => $args[$i],
                $isNamed => $args[$name],
                $parameter->isDefaultValueAvailable() => $parameter->getDefaultValue(),
                default => throw new InvalidArgumentException("Missing argument `$name`."),
            };
        }

        return $finalArgs;
    }

    /**
     * @param list<mixed> $args
     */
    public static function assertArguments(\ReflectionFunctionAbstract $method, array $args): void
    {
        $required = $method->getNumberOfRequiredParameters();
        if (\count($args) < $required) {
            throw new InvalidArgumentException(\sprintf(
                'Too few arguments to function %s, %d passed and %s %d expected',
                self::methodName($method),
                \count($args),
                $required < $method->getNumberOfParameters() || $method->isVariadic() ? 'at least' : 'exactly',
                $required,
            ));
        }

        $parameters = $method->getParameters();
        $variadic = $method->isVariadic() ? (\end($parameters) ?: null) : null;
        foreach ($args as $position => $arg) {
            $parameter = $parameters[$position] ?? $variadic;
            if ($parameter === null) {
                return;
            }

            $type = $parameter->getType();
            if ($type !== null && !self::accepts($type, $parameter, $arg)) {
                throw new InvalidArgumentException(\sprintf(
                    '%s: Argument #%d%s must be of type %s, %s given',
                    self::methodName($method),
                    $position + 1,
                    $parameter->isVariadic() ? '' : ' ($' . $parameter->name . ')',
                    $type,
                    \get_debug_type($arg),
                ));
            }
        }
    }

    private static function accepts(\ReflectionType $type, \ReflectionParameter $parameter, mixed $value): bool
    {
        if ($value === null && $type->allowsNull()) {
            return true;
        }

        if ($type instanceof \ReflectionUnionType) {
            foreach ($type->getTypes() as $member) {
                if (self::accepts($member, $parameter, $value)) {
                    return true;
                }
            }

            return false;
        }

        if ($type instanceof \ReflectionIntersectionType) {
            foreach ($type->getTypes() as $member) {
                if (!self::accepts($member, $parameter, $value)) {
                    return false;
                }
            }

            return true;
        }

        \assert($type instanceof \ReflectionNamedType);

        return match ($type->getName()) {
            'mixed' => true,
            'null' => $value === null,
            'int' => \is_int($value),
            'float' => \is_float($value) || \is_int($value),
            'string' => \is_string($value),
            'bool' => \is_bool($value),
            'false' => $value === false,
            'true' => $value === true,
            'array' => \is_array($value),
            'iterable' => \is_iterable($value),
            'callable' => \is_callable($value),
            'object' => \is_object($value),
            'self' => $value instanceof ($parameter->getDeclaringClass()?->name ?? ''),
            'parent' => $value instanceof (($parameter->getDeclaringClass()?->getParentClass() ?: null)?->name ?? ''),
            default => $value instanceof ($type->getName()),
        };
    }

    private static function methodName(\ReflectionFunctionAbstract $method): string
    {
        if ($method instanceof \ReflectionMethod) {
            // render class and method name
            return $method->getDeclaringClass()->getName() . '::' . $method->getName() . '()';
        }

        return $method->getName() . '()';
    }
}
