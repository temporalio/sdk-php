<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Internal\Declaration\Instantiator;

use Temporal\Internal\Declaration\NexusServiceInstance;
use Temporal\Internal\Declaration\Prototype\NexusServicePrototype;
use Temporal\Internal\Declaration\Reader\NexusServiceReader;
use Temporal\Nexus\Exception\InvalidArgumentException;
use Temporal\Nexus\Exception\NexusException;
use Temporal\Nexus\Handler\Internal\MethodOperationHandler;
use Temporal\Nexus\Handler\OperationHandlerInterface;

/**
 * Binds a {@see NexusServicePrototype} to its implementation and builds the
 * per-operation handler map keyed by wire operation name.
 */
final class NexusServiceInstantiator
{
    public function instantiate(NexusServicePrototype $prototype): NexusServiceInstance
    {
        $instance = $this->resolveInstance($prototype);
        $handlers = $this->buildOperationHandlers($prototype, $instance);

        return new NexusServiceInstance($prototype, $handlers);
    }

    private function resolveInstance(NexusServicePrototype $prototype): object
    {
        $factory = $prototype->getFactory();
        if ($factory !== null) {
            $instance = $factory();
            if (!\is_object($instance)) {
                throw new InvalidArgumentException(\sprintf(
                    'Nexus service factory for "%s" must return an object, got %s',
                    $prototype->getID(),
                    \get_debug_type($instance),
                ));
            }
            return $instance;
        }

        $reflection = $prototype->getClass();
        if (!$reflection->isInstantiable() || $reflection->getConstructor()?->getNumberOfRequiredParameters() > 0) {
            throw new NexusException(\sprintf(
                'Service implementation for "%s" cannot be instantiated without arguments — bind via withInstance() or withFactory()',
                $prototype->getID(),
            ));
        }

        return $reflection->newInstance();
    }

    /**
     * @return array<string, OperationHandlerInterface>
     */
    private function buildOperationHandlers(NexusServicePrototype $prototype, object $instance): array
    {
        $handlers = [];

        foreach ($prototype->getOperations() as $operation) {
            $method = $operation->handler;
            $handlers[$operation->name] = NexusServiceReader::returnsOperationHandler($method)
                ? $method->invoke($instance)
                : new MethodOperationHandler($instance, $method);
        }

        return $handlers;
    }
}
