<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Unit\Declaration;

use Temporal\Internal\Declaration\Prototype\ActivityPrototype;
use Temporal\Internal\Declaration\Reader\ActivityReader;
use Temporal\Tests\Unit\Declaration\Fixture\ActivitiesWithPublicMethods;
use Temporal\Tests\Unit\Declaration\Fixture\ChildActivityMethods;

#[\Testo\Filter\Group('unit', 'declaration')]
class ActivityDeclarationTestCase extends AbstractDeclaration
{
    /**
     * @param array<ActivityPrototype> $prototypes
     * @return array<string>
     */
    private function arrayToActivityNames(array $prototypes): array
    {
        return array_map(static fn(ActivityPrototype $proto) => $proto->getID(), $prototypes);
    }

    /**
     * @param ActivityReader $reader
     * @throws \ReflectionException
     */
    #[\Testo\Data\DataProvider('activityReaderDataProvider')]
    #[\Testo\Test]
    public function testActivitiesFromPublicNonStaticMethods(ActivityReader $reader): void
    {
        $prototypes = $reader->fromClass(ActivitiesWithPublicMethods::class);

        \Testo\Assert::count($prototypes, 3);

        \Testo\Assert::same($this->arrayToActivityNames($prototypes), ['a', 'b', 'c']);
    }

    /**
     * @param ActivityReader $reader
     * @throws \ReflectionException
     */
    #[\Testo\Data\DataProvider('activityReaderDataProvider')]
    #[\Testo\Test]
    public function testInheritedActivities(ActivityReader $reader): void
    {
        $prototypes = $reader->fromClass(ChildActivityMethods::class);

        \Testo\Assert::count($prototypes, 3);

        $names = $this->arrayToActivityNames($prototypes);

        \Testo\Assert::same($names, ['activityMethodFromInterface', 'prefix.alternativeActivityName', 'activityMethod']);
    }
}
