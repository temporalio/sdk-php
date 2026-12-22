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
use Temporal\Activity\ActivityMethod;
use Temporal\Activity\ActivityOptionsInterface;
use Temporal\Worker\FeatureFlags;
use Temporal\Interceptor\WorkflowOutboundCalls\ExecuteActivityInput;
use Temporal\Interceptor\WorkflowOutboundCalls\ExecuteLocalActivityInput;
use Temporal\Interceptor\WorkflowOutboundCallsInterceptor;
use Temporal\Internal\Declaration\Prototype\ActivityPrototype;
use Temporal\Internal\Interceptor\Pipeline;
use Temporal\Internal\Support\Reflection;
use Temporal\Internal\Promise\WorkflowPromise;
use Temporal\Internal\Workflow\Process\Awaiter;
use Temporal\Workflow\WorkflowContextInterface;

/**
 * @template-covariant T of object
 * @mixin T
 */
final class ActivityProxy extends Proxy
{
    /**
     * @var string
     */
    private const ERROR_UNDEFINED_ACTIVITY_METHOD =
        'The given stub class "%s" does not contain an activity method named "%s"';

    /**
     * @var array<ActivityPrototype>
     */
    private array $activities;

    private string $class;
    private ActivityOptionsInterface $options;
    private WorkflowContextInterface $ctx;

    /**
     * @param class-string<T> $class
     * @param array<ActivityPrototype> $activities
     * @param Pipeline<WorkflowOutboundCallsInterceptor, PromiseInterface> $callsInterceptor
     */
    public function __construct(
        string $class,
        array $activities,
        ActivityOptionsInterface $options,
        WorkflowContextInterface $ctx,
        private Pipeline $callsInterceptor,
    ) {
        $this->activities = $activities;
        $this->class = $class;
        $this->options = $options;
        $this->ctx = $ctx;
    }

    public function __call(string $method, array $args = []): mixed
    {
        Awaiter::assertManaged();

        $prototype = $this->findPrototypeByHandlerNameOrFail($method);
        $type = $prototype->getHandler()->getReturnType();
        $options = $this->options->mergeWith($prototype->getMethodRetry());

        $args = Reflection::orderArguments($prototype->getHandler(), $args);

        if (FeatureFlags::$warnOnActivityMethodWithoutAttribute && !$prototype->getHandler()->getAttributes(ActivityMethod::class, \ReflectionAttribute::IS_INSTANCEOF)) {
            \trigger_error(
                \sprintf(
                    'Using implicit activity methods is deprecated. Explicitly mark activity method %s with #[%s] attribute instead.',
                    $prototype->getHandler()->getDeclaringClass()->getName() . '::' . $method,
                    ActivityMethod::class,
                ),
                \E_USER_DEPRECATED,
            );
        }

        $result = $prototype->isLocalActivity()
            // Run local activity through an interceptor pipeline
            ? $this->callsInterceptor->with(
                fn(ExecuteLocalActivityInput $input): PromiseInterface => WorkflowPromise::unwrap($this->ctx
                    ->newUntypedActivityStub($input->options)
                    ->executeAsync($input->type, $input->args, $input->returnType, true)),
                /** @see WorkflowOutboundCallsInterceptor::executeLocalActivity() */
                'executeLocalActivity',
            )(
                new ExecuteLocalActivityInput(
                    $prototype->getID(),
                    $args,
                    $options,
                    $type,
                    $prototype->getHandler(),
                )
            )

            // Run activity through an interceptor pipeline
            : $this->callsInterceptor->with(
                fn(ExecuteActivityInput $input): PromiseInterface => WorkflowPromise::unwrap($this->ctx
                    ->newUntypedActivityStub($input->options)
                    ->executeAsync($input->type, $input->args, $input->returnType)),
                /** @see WorkflowOutboundCallsInterceptor::executeActivity() */
                'executeActivity',
            )(
                new ExecuteActivityInput(
                    $prototype->getID(),
                    $args,
                    $options,
                    $type,
                    $prototype->getHandler(),
                )
            );

        return Awaiter::await($result);
    }

    private function findPrototypeByHandlerNameOrFail(string $name): ActivityPrototype
    {
        $prototype = $this->findPrototypeByHandlerName($this->activities, $name);

        if ($prototype === null) {
            throw new \BadMethodCallException(
                \sprintf(self::ERROR_UNDEFINED_ACTIVITY_METHOD, $this->class, $name),
            );
        }

        return $prototype;
    }
}
