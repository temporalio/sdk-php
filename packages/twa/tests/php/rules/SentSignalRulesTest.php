<?php

declare(strict_types=1);

namespace App\Rules;

use App\ParentWorkflow;
use Temporal\Twa\Message;
use Temporal\Twa\Run;
use Temporal\Twa\World;

final class SentSignalRulesTest
{
    private static function world(): World
    {
        return World::of(ParentWorkflow::class)
            ->withArguments('ann', 'Ann')
            ->withResults('Child', 'done');
    }

    public function testParentSignalsTheChildOnce(): void
    {
        self::world()->assertWhen(Run::status('completed'), Message::of('unblock')->with('go')->sent()->equals(1));
    }

    public function testSignalGoesToTheChild(): void
    {
        self::world()->assertWhen(Run::status('completed'), Message::of('unblock')->with('go')->sentToChild('Child')->equals(1));
    }

    public function testNoSignalGoesToAnExternalWorkflow(): void
    {
        self::world()->assertAlways(Message::of('unblock')->sentToWorkflow('other')->equals(0));
    }
}
