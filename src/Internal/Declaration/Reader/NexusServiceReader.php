<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Internal\Declaration\Reader;

use Temporal\DataConverter\Type;
use Temporal\Internal\Declaration\Graph\ClassNode;
use Temporal\Internal\Declaration\Prototype\NexusOperationPrototype;
use Temporal\Internal\Declaration\Prototype\NexusServicePrototype;
use Temporal\Nexus\Attribute\Operation;
use Temporal\Nexus\Attribute\Service;
use Temporal\Nexus\Attribute\ServiceHandler;
use Temporal\Nexus\Exception\InvalidArgumentException;
use Temporal\Nexus\Handler\OperationHandlerInterface;
use Temporal\Nexus\Handler\OperationStartResult;
use Temporal\Nexus\NexusClient;

/**
 * Reads `#[Service]` contracts and the `#[ServiceHandler]` classes that serve them.
 *
 * @template-extends Reader<NexusServicePrototype>
 */
class NexusServiceReader extends Reader
{
    /**
     * @internal
     */
    public static function returnsOperationHandler(\ReflectionMethod $method): bool
    {
        return self::isInstanceOf($method->getReturnType(), OperationHandlerInterface::class);
    }

    /**
     * @internal
     */
    public static function returnsStartResult(\ReflectionMethod $method): bool
    {
        return self::isInstanceOf($method->getReturnType(), OperationStartResult::class);
    }

    /**
     * @internal
     */
    public static function acceptsNexusClient(\ReflectionParameter $parameter): bool
    {
        return self::isInstanceOf($parameter->getType(), NexusClient::class);
    }

    /**
     * @param class-string $class
     */
    public function fromClass(string $class): NexusServicePrototype
    {
        $contract = new \ReflectionClass($class);
        $service = $this->reader->firstClassMetadata($contract, Service::class);
        if ($service === null || !$contract->isInterface()) {
            throw new InvalidArgumentException(\sprintf(
                'Nexus service contract %s must be an interface with the #[Service] attribute',
                $class,
            ));
        }

        $graph = new ClassNode($contract);
        $name = $service->name !== '' ? $service->name : $contract->getShortName();

        $this->assertServiceNamesMatch($this->serviceNodes($graph), $contract, $name);

        return new NexusServicePrototype($name, $this->collectOperations($graph), $contract);
    }

    /**
     * @param class-string $class
     */
    public function fromHandler(string $class): NexusServicePrototype
    {
        $reflection = new \ReflectionClass($class);
        $attribute = $this->reader->firstClassMetadata($reflection, ServiceHandler::class);
        if ($attribute === null) {
            throw new InvalidArgumentException(\sprintf('Missing #[ServiceHandler] attribute on %s', $class));
        }

        $contract = $this->fromClass($attribute->service);
        $operations = [];
        $failures = [];

        foreach ($contract->getOperations() as $operation) {
            try {
                $operations[$operation->name] = $this->bindOperation($operation, $reflection);
            } catch (InvalidArgumentException $exception) {
                $failures[] = $exception->getMessage();
            }
        }

        if ($failures !== []) {
            throw new InvalidArgumentException(\sprintf(
                'Nexus service handler %s does not match the contract %s: %s',
                $class,
                $attribute->service,
                \implode(', ', $failures),
            ));
        }

        return new NexusServicePrototype($contract->getID(), $operations, $reflection);
    }

    /**
     * @param class-string $class
     */
    private static function isInstanceOf(?\ReflectionType $type, string $class): bool
    {
        return $type instanceof \ReflectionNamedType
            && !$type->allowsNull()
            && !$type->isBuiltin()
            && \is_a($type->getName(), $class, true);
    }

    private static function describeType(Type $type): string
    {
        $nullable = $type->allowsNull() && !\in_array($type->getName(), [Type::TYPE_ANY, Type::TYPE_VOID, Type::TYPE_NULL], true);

        return ($nullable ? '?' : '') . $type->getName();
    }

    /**
     * @param \ReflectionClass<object> $handler
     */
    private function bindOperation(
        NexusOperationPrototype $operation,
        \ReflectionClass $handler,
    ): NexusOperationPrototype {
        if (!$handler->hasMethod($operation->methodName)) {
            throw new InvalidArgumentException("method {$operation->methodName}() is missing");
        }

        $method = $handler->getMethod($operation->methodName);
        if (!$this->isValidMethod($method) || $method->isStatic() || $method->isAbstract()) {
            throw new InvalidArgumentException(
                "method {$operation->methodName}() must be public, non-static and non-abstract",
            );
        }

        if (self::returnsOperationHandler($method)) {
            if ($method->getNumberOfParameters() !== 0) {
                throw new InvalidArgumentException(
                    "method {$operation->methodName}() returns an operation handler and must have no parameters",
                );
            }
        } else {
            $this->assertSignatureMatches($operation, $method);
        }

        return new NexusOperationPrototype(
            name: $operation->name,
            methodName: $operation->methodName,
            inputType: $operation->inputType,
            outputType: $operation->outputType,
            handler: $method,
        );
    }

    private function assertSignatureMatches(NexusOperationPrototype $operation, \ReflectionMethod $method): void
    {
        $inputs = \array_values(\array_filter(
            $method->getParameters(),
            static fn(\ReflectionParameter $parameter): bool => !self::acceptsNexusClient($parameter),
        ));
        if (\count($inputs) > 1) {
            throw new InvalidArgumentException("method {$operation->methodName}() must have no more than one input");
        }

        $inputType = $inputs === [] ? new Type(Type::TYPE_VOID) : Type::create($inputs[0]->getType());
        if ($inputType != $operation->inputType) {
            throw new InvalidArgumentException(\sprintf(
                'method %s() has the input type %s, the contract has %s',
                $operation->methodName,
                self::describeType($inputType),
                self::describeType($operation->inputType),
            ));
        }

        if (self::returnsStartResult($method)) {
            return;
        }

        $outputType = Type::create($method->getReturnType());
        if ($outputType != $operation->outputType) {
            throw new InvalidArgumentException(\sprintf(
                'method %s() has the return type %s, the contract has %s',
                $operation->methodName,
                self::describeType($outputType),
                self::describeType($operation->outputType),
            ));
        }
    }

    /**
     * Reject hierarchies whose other `#[Service]` types declare a different service name.
     *
     * @param array<class-string, \ReflectionClass<object>> $serviceNodes
     * @param \ReflectionClass<object> $contract
     */
    private function assertServiceNamesMatch(array $serviceNodes, \ReflectionClass $contract, string $name): void
    {
        foreach ($serviceNodes as $node) {
            if ($node->getName() === $contract->getName()) {
                continue;
            }

            $service = $this->reader->firstClassMetadata($node, Service::class);
            \assert($service !== null);
            $nodeName = $service->name !== '' ? $service->name : $node->getShortName();
            if ($nodeName !== $name) {
                throw new InvalidArgumentException(
                    "Interface {$node->getName()} has a service attribute whose name ({$nodeName}) "
                    . "does not match the expected name on the contract ({$name})",
                );
            }
        }
    }

    /**
     * Collect every `#[Service]`-annotated type across the hierarchy, keyed by class name.
     *
     * @return array<class-string, \ReflectionClass<object>>
     */
    private function serviceNodes(ClassNode $graph): array
    {
        $matches = [];
        foreach ($graph as $edge) {
            foreach ($edge as $node) {
                $reflection = $node->getReflection();
                if ($this->reader->firstClassMetadata($reflection, Service::class) !== null) {
                    $matches[$reflection->getName()] = $reflection;
                }
            }
        }

        return $matches;
    }

    /**
     * @return array<string, NexusOperationPrototype>
     */
    private function collectOperations(ClassNode $graph): array
    {
        $operationFailures = [];
        $operations = [];

        foreach (\array_keys($graph->getAllMethods()) as $name) {
            $first = null;
            /** @var \Traversable<ClassNode, \ReflectionMethod> $group */
            foreach ($graph->getMethods($name) as $group) {
                foreach ($group as $method) {
                    try {
                        $attribute = $this->reader->firstFunctionMetadata($method, Operation::class);
                        if ($attribute === null) {
                            continue;
                        }

                        $current = $this->operationFromMethod($method, $attribute);
                        if ($first === null) {
                            $first = $current;
                            if (isset($operations[$first->name])) {
                                $operationFailures[] = "Multiple operations named '{$first->name}'";
                                break 2;
                            }
                            $operations[$first->name] = $first;
                        } elseif (
                            $first->name !== $current->name
                            || $first->inputType != $current->inputType
                            || $first->outputType != $current->outputType
                        ) {
                            $operationFailures[] = "{$method->getName()} on {$method->getDeclaringClass()->getName()} "
                                . 'mismatches against another operation of the same name/signature';
                            break 2;
                        }
                    } catch (\Exception $exception) {
                        $operationFailures[] = "{$method->getName()} on {$method->getDeclaringClass()->getName()} "
                            . "is invalid: {$exception->getMessage()}";
                        break 2;
                    }
                }
            }
        }

        if (\count($operationFailures) > 0) {
            throw new InvalidArgumentException(
                \count($operationFailures) . ' operation(s) were invalid, reasons: '
                . \implode(', ', $operationFailures),
            );
        }

        if (\count($operations) === 0) {
            throw new InvalidArgumentException('No operations defined');
        }

        return $operations;
    }

    private function operationFromMethod(\ReflectionMethod $method, Operation $attribute): NexusOperationPrototype
    {
        if ($method->getNumberOfParameters() > 1) {
            throw new InvalidArgumentException('Can have no more than one parameter');
        }
        if ($method->isStatic()) {
            throw new InvalidArgumentException('Cannot be static');
        }

        $inputType = new Type(Type::TYPE_VOID);
        if ($method->getNumberOfParameters() === 1) {
            $inputType = Type::create($method->getParameters()[0]->getType());
        }

        return new NexusOperationPrototype(
            name: $attribute->name !== '' ? $attribute->name : $method->getName(),
            methodName: $method->getName(),
            inputType: $inputType,
            outputType: Type::create($method->getReturnType()),
            handler: $method,
        );
    }
}
