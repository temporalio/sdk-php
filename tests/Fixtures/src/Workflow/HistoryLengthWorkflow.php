<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Workflow;

use Temporal\Activity\ActivityOptions;
use Temporal\Tests\Activity\SimpleActivity;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowMethod;

#[Workflow\WorkflowInterface]
class HistoryLengthWorkflow
{
    #[WorkflowMethod(name: 'HistoryLengthWorkflow')]
    public function handler(string $input): array
    {
        $result = [Workflow::getInfo()->historyLength];
        $simple = Workflow::newActivityStub(
            SimpleActivity::class,
            ActivityOptions::new()->withStartToCloseTimeout(5),
        );

        $str = Workflow::sideEffect(
            static function () use ($input): string {
                return $input . '-42';
            },
        );
        $result[] = Workflow::getInfo()->historyLength;

        $simple->lower($str);
        $result[] = Workflow::getInfo()->historyLength;

        $simple->lower($str);
        $result[] = Workflow::getInfo()->historyLength;

        $simple->lower($str);
        $result[] = Workflow::getInfo()->historyLength;

        return $result;
    }
}
