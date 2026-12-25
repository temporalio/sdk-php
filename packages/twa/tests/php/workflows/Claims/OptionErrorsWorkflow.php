<?php

declare(strict_types=1);

namespace App\Claims;

use App\Branches\ShopActivity;
use Temporal\Activity\ActivityOptions;
use Temporal\Activity\LocalActivityOptions;
use Temporal\Common\RetryOptions;
use Temporal\Common\SideEffectOptions;
use Temporal\Workflow;
use Temporal\Workflow\AwaitOptions;
use Temporal\Workflow\ChildWorkflowOptions;
use Temporal\Workflow\ContinueAsNewOptions;
use Temporal\Workflow\NexusOperationOptions;
use Temporal\Workflow\TimerOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OptionErrorsWorkflow
{
    #[WorkflowMethod]
    public function run(string $form)
    {
        $zero = 0;
        switch ($form) {
            case 'activity':
                return yield Workflow::executeActivity('pay', [], ActivityOptions::new()->withStartToCloseTimeout(\intdiv(1, $zero)));
            case 'untyped stub':
                return yield Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(\intdiv(1, $zero)))->execute('pay');
            case 'stub':
                $shop = Workflow::newActivityStub(ShopActivity::class, ActivityOptions::new()->withStartToCloseTimeout(\intdiv(1, $zero)));
                return yield $shop->order();
            case 'stub without a use':
                $shop = Workflow::newActivityStub(ShopActivity::class, ActivityOptions::new()->withStartToCloseTimeout(\intdiv(1, $zero)));
                return yield Workflow::timer(1);
            case 'retry options':
                $retry = RetryOptions::new()->withMaximumAttempts(\intdiv(1, $zero));
                return yield Workflow::executeActivity('pay', [], ActivityOptions::new()->withRetryOptions($retry));
            case 'nested retry options':
                return yield Workflow::executeActivity(
                    'pay',
                    [],
                    ActivityOptions::new()->withRetryOptions(RetryOptions::new()->withMaximumAttempts(\intdiv(1, $zero))),
                );
            case 'local activity':
                return yield Workflow::executeActivity('pay', [], LocalActivityOptions::new()->withStartToCloseTimeout(\intdiv(1, $zero)));
            case 'child':
                return yield Workflow::executeChildWorkflow('Child', [], ChildWorkflowOptions::new()->withWorkflowRunTimeout(\intdiv(1, $zero)));
            case 'child stub':
                return yield Workflow::newUntypedChildWorkflowStub('Child', ChildWorkflowOptions::new()->withWorkflowRunTimeout(\intdiv(1, $zero)))->execute();
            case 'continue as new':
                return yield Workflow::continueAsNew('Next', [], ContinueAsNewOptions::new()->withWorkflowRunTimeout(\intdiv(1, $zero)));
            case 'nexus':
                $options = NexusOperationOptions::new()->withEndpoint('endpoint')->withService('Service');
                return yield Workflow::executeNexusOperation('greet', ['A'], $options->withScheduleToCloseTimeout(\intdiv(1, $zero)));
            case 'timer':
                return yield Workflow::timer(1, TimerOptions::new()->withSummary((string) \intdiv(1, $zero)));
            case 'await':
                return yield Workflow::awaitWithTimeout(
                    AwaitOptions::new(1, TimerOptions::new()->withSummary((string) \intdiv(1, $zero))),
                    static fn(): bool => false,
                );
            case 'await interval':
                return yield Workflow::awaitWithTimeout(AwaitOptions::new(1)->withInterval(\intdiv(1, $zero)), static fn(): bool => false);
            case 'side effect':
                return yield Workflow::sideEffect(static fn(): int => 1, SideEffectOptions::new()->withSummary((string) \intdiv(1, $zero)));
            case 'helper':
                return yield Workflow::executeActivity('pay', [], $this->options($zero));
            case 'choice':
                $shop = $zero === 0
                    ? Workflow::newActivityStub(ShopActivity::class, ActivityOptions::new()->withStartToCloseTimeout(\intdiv(1, $zero)))
                    : Workflow::newActivityStub(ShopActivity::class, ActivityOptions::new());
                return yield $shop->order();
        }
    }

    private function options(int $divisor): ActivityOptions
    {
        return ActivityOptions::new()->withStartToCloseTimeout(\intdiv(1, $divisor));
    }
}
