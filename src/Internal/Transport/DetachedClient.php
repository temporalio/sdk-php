<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Internal\Transport;

use React\Promise\PromiseInterface;
use Temporal\Worker\Transport\Command\CommandInterface;
use Temporal\Worker\Transport\Command\RequestInterface;
use Temporal\Worker\Transport\Command\ServerResponseInterface;
use Temporal\Workflow\WorkflowContextInterface;

/**
 * @internal Client is an internal library class, please do not use it in your code.
 * @psalm-internal Temporal\Internal\Transport
 */
final class DetachedClient implements ClientInterface
{
    /** @var \WeakMap<PromiseInterface, int> */
    private \WeakMap $requests;

    /**
     * @param \Closure(list<int>): void $cleanup Handler that removes requests from the parent using their IDs.
     * @psalm-suppress PropertyTypeCoercion
     */
    public function __construct(
        private ClientInterface $parent,
        private \Closure $cleanup,
    ) {
        $this->requests = new \WeakMap();
    }

    #[\Override]
    public function request(RequestInterface $request, ?WorkflowContextInterface $context = null): PromiseInterface
    {
        $promise = $this->parent->request($request, $context);
        $this->requests[$promise] = $request->getID();

        return $promise;
    }

    #[\Override]
    public function send(CommandInterface $request): void
    {
        $this->parent->send($request);
    }

    #[\Override]
    public function isQueued(CommandInterface $command): bool
    {
        return $this->parent->isQueued($command);
    }

    #[\Override]
    public function cancel(CommandInterface $command): void
    {
        $this->parent->cancel($command);
    }

    #[\Override]
    public function reject(CommandInterface $command, \Throwable $reason): void
    {
        $this->parent->reject($command, $reason);
    }

    #[\Override]
    public function dispatch(ServerResponseInterface $response): void
    {
        $this->parent->dispatch($response);
    }

    #[\Override]
    public function fork(): ClientInterface
    {
        return $this->parent->fork();
    }

    /**
     * @psalm-suppress DocblockTypeContradiction
     */
    public function destroy(): void
    {
        if (!isset($this->cleanup)) {
            return;
        }

        ($this->cleanup)(\iterator_to_array($this->requests, false));
        unset($this->parent, $this->cleanup, $this->requests);
    }
}
