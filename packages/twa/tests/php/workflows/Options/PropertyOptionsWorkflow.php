<?php

declare(strict_types=1);

namespace App\Options;

use Temporal\Activity\ActivityOptions;
use Temporal\Common\RetryOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PropertyOptionsWorkflow
{
    private ActivityOptions $options;

    public function __construct()
    {
        $this->options = self::shared()->withRetryOptions(RetryOptions::new()->withMaximumAttempts(1));
    }

    #[WorkflowMethod]
    public function run()
    {
        $first = yield Workflow::executeActivity('a', [], $this->options, 'int');
        $second = yield Workflow::executeActivity('a', [], $this->limited(2), 'int');
        $stub = Workflow::newUntypedActivityStub(self::shared()->withTaskQueue('queue'));

        return [$first, $second, yield $stub->execute('a', [], 'int')];
    }

    private static function shared(): ActivityOptions
    {
        $options = ActivityOptions::new()->withStartToCloseTimeout(5);

        return $options;
    }

    private function limited(int $attempts): ActivityOptions
    {
        return $this->options->withRetryOptions(RetryOptions::new()->withMaximumAttempts($attempts));
    }
}
