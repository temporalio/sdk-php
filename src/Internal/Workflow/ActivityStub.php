<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Internal\Workflow;

use React\Promise\PromiseInterface;
use Temporal\Activity\ActivityOptions;
use Temporal\Activity\ActivityOptionsInterface;
use Temporal\DataConverter\EncodedValues;
use Temporal\DataConverter\Type;
use Temporal\Interceptor\Header;
use Temporal\Interceptor\HeaderInterface;
use Temporal\Internal\Marshaller\MarshallerInterface;
use Temporal\Internal\Promise\WorkflowPromise;
use Temporal\Internal\Workflow\Process\Awaiter;
use Temporal\Internal\Transport\Request\ExecuteActivity;
use Temporal\Internal\Transport\Request\ExecuteLocalActivity;
use Temporal\Worker\Transport\Command\RequestInterface;
use Temporal\Workflow;
use Temporal\Workflow\ActivityStubInterface;

final class ActivityStub implements ActivityStubInterface
{
    /** @var MarshallerInterface<array> */
    private MarshallerInterface $marshaller;

    private ActivityOptionsInterface $options;
    private HeaderInterface $header;

    /**
     * @param MarshallerInterface<array> $marshaller
     */
    public function __construct(
        MarshallerInterface $marshaller,
        ActivityOptionsInterface $options,
        HeaderInterface|array $header,
    ) {
        $this->marshaller = $marshaller;
        $this->options = $options;
        $this->header = \is_array($header) ? Header::fromValues($header) : $header;
    }

    public function getOptions(): ActivityOptionsInterface
    {
        return $this->options;
    }

    public function getOptionsArray(): array
    {
        return $this->marshaller->marshal($this->getOptions());
    }

    public function execute(
        string $name,
        array $args = [],
        Type|string|\ReflectionClass|\ReflectionType|null $returnType = null,
        bool $isLocalActivity = false,
    ): mixed {
        Awaiter::assertManaged();

        return Awaiter::await($this->executeAsync($name, $args, $returnType, $isLocalActivity));
    }

    public function executeAsync(
        string $name,
        array $args = [],
        Type|string|\ReflectionClass|\ReflectionType|null $returnType = null,
        bool $isLocalActivity = false,
    ): PromiseInterface {
        $taskQueue = $this->options instanceof ActivityOptions
            ? $this->options->taskQueue
            : null;

        $arguments = EncodedValues::fromValues($args);

        $request = $isLocalActivity
            ? new ExecuteLocalActivity($name, $arguments, $this->getOptionsArray(), $this->header, $taskQueue)
            : new ExecuteActivity($name, $arguments, $this->getOptionsArray(), $this->header, $taskQueue);

        return WorkflowPromise::of(EncodedValues::decodePromise($this->request($request), $returnType));
    }

    protected function request(RequestInterface $request): PromiseInterface
    {
        return Workflow::getCurrentContext()->request($request);
    }
}
